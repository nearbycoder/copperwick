//! The llama.cpp engine. One per process (llama.cpp's backend is global).

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("This build of Copperwick doesn't include the on-device model.")]
    Unavailable,
    #[error("Couldn't load the model: {0}")]
    Load(String),
    #[error("The model failed while answering: {0}")]
    Generate(String),
}

/// Whether to put the model on the GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuChoice {
    /// GPU when one is available and worthwhile (Apple silicon, a Vulkan device), else CPU.
    Auto,
    Off,
}

#[cfg(feature = "llama")]
mod imp {
    use std::num::NonZeroU32;
    use std::path::Path;
    use std::sync::OnceLock;

    use llama_cpp_2::context::params::LlamaContextParams;
    use llama_cpp_2::llama_backend::LlamaBackend;
    use llama_cpp_2::llama_batch::LlamaBatch;
    use llama_cpp_2::model::LlamaModel;
    use llama_cpp_2::model::params::LlamaModelParams;
    use llama_cpp_2::sampling::LlamaSampler;

    use super::{EngineError, GpuChoice};

    static BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();

    fn backend() -> Result<&'static LlamaBackend, EngineError> {
        BACKEND
            .get_or_init(|| {
                #[cfg(feature = "vulkan")]
                {
                    // Backends ship next to the executable (or in `llama-backends/` beside it).
                    if let Ok(exe) = std::env::current_exe()
                        && let Some(dir) = exe.parent()
                    {
                        let sub = dir.join("llama-backends");
                        let path = if sub.is_dir() { sub } else { dir.to_path_buf() };
                        llama_cpp_2::llama_backend::load_backends_from_path(&path);
                    }
                    llama_cpp_2::llama_backend::load_backends();
                }
                let mut b = LlamaBackend::init().map_err(|e| e.to_string())?;
                if std::env::var_os("COPPERWICK_LLAMA_LOG").is_none() {
                    b.void_logs();
                }
                Ok(b)
            })
            .as_ref()
            .map_err(|e| EngineError::Load(e.clone()))
    }

    pub struct Engine {
        model: LlamaModel,
        gpu: bool,
        threads: i32,
    }

    impl Engine {
        pub fn load(path: &Path, gpu: GpuChoice) -> Result<Engine, EngineError> {
            let backend = backend()?;
            // Apple silicon: Metal. Intel Macs: CPU (their GPUs are rarely faster for this).
            // Elsewhere: whatever GPU backend loaded (Vulkan), else CPU.
            let want_gpu = gpu == GpuChoice::Auto
                && backend.supports_gpu_offload()
                && !(cfg!(target_os = "macos") && cfg!(target_arch = "x86_64"));
            let params = LlamaModelParams::default().with_n_gpu_layers(if want_gpu { 999 } else { 0 });
            let model =
                LlamaModel::load_from_file(backend, path, &params).map_err(|e| EngineError::Load(e.to_string()))?;
            let threads = std::thread::available_parallelism().map(|n| n.get() as i32).unwrap_or(4).clamp(1, 8);
            Ok(Engine { model, gpu: want_gpu, threads })
        }

        pub fn uses_gpu(&self) -> bool {
            self.gpu
        }

        pub fn describe(&self) -> String {
            let accel = if !self.gpu {
                "CPU"
            } else if cfg!(target_os = "macos") {
                "Metal GPU"
            } else {
                "Vulkan GPU"
            };
            format!("{:.1}B parameters on the {accel}", self.model.n_params() as f64 / 1e9)
        }

        /// Generate from `prompt` until the grammar completes or `max_tokens`, greedily (the same
        /// question gives the same plan).
        pub fn generate(&self, prompt: &str, grammar: &str, max_tokens: usize) -> Result<String, EngineError> {
            let backend = backend()?;
            let vocab = self.model.vocab();
            let tokens = vocab.tokenize(prompt.as_bytes(), true, true);
            let n_prompt = tokens.len();
            if n_prompt == 0 {
                return Err(EngineError::Generate("empty prompt".into()));
            }
            let n_ctx = (n_prompt + max_tokens + 64).next_power_of_two().clamp(2048, 8192) as u32;
            if n_prompt + max_tokens > n_ctx as usize {
                return Err(EngineError::Generate("the question and context are too long".into()));
            }
            let ctx_params = LlamaContextParams::default()
                .with_n_ctx(NonZeroU32::new(n_ctx))
                .with_n_batch(512)
                .with_n_threads(self.threads)
                .with_n_threads_batch(self.threads);
            let mut ctx =
                self.model.new_context(backend, ctx_params).map_err(|e| EngineError::Generate(e.to_string()))?;

            // Feed the prompt in batches; ask for logits only on its last token.
            let mut batch = LlamaBatch::new(512, 1);
            for (chunk_i, chunk) in tokens.chunks(512).enumerate() {
                batch.clear();
                for (i, t) in chunk.iter().enumerate() {
                    let pos = (chunk_i * 512 + i) as i32;
                    let last = chunk_i * 512 + i == n_prompt - 1;
                    batch.add(*t, pos, &[0], last).map_err(|e| EngineError::Generate(e.to_string()))?;
                }
                ctx.decode(&mut batch).map_err(|e| EngineError::Generate(e.to_string()))?;
            }

            let grammar_sampler = LlamaSampler::grammar(&self.model, grammar, "root")
                .map_err(|e| EngineError::Generate(format!("grammar: {e:?}")))?;
            let mut sampler = LlamaSampler::chain_simple([grammar_sampler, LlamaSampler::greedy()]);
            let mut out = Vec::with_capacity(max_tokens.saturating_mul(4));
            let mut last_idx = batch.n_tokens() - 1;
            for pos in (n_prompt as i32..).take(max_tokens) {
                let token = sampler.sample(&ctx, last_idx);
                if vocab.is_eog(token) {
                    break;
                }
                out.extend(vocab.token_to_piece(token, false, None));
                batch.clear();
                batch.add(token, pos, &[0], true).map_err(|e| EngineError::Generate(e.to_string()))?;
                ctx.decode(&mut batch).map_err(|e| EngineError::Generate(e.to_string()))?;
                last_idx = 0;
            }
            Ok(match String::from_utf8(out) {
                Ok(s) => s,
                Err(e) => {
                    let valid = e.utf8_error().valid_up_to();
                    let mut bytes = e.into_bytes();
                    bytes.truncate(valid);
                    String::from_utf8(bytes).unwrap_or_default()
                }
            })
        }
    }
}

#[cfg(feature = "llama")]
pub use imp::Engine;

#[cfg(not(feature = "llama"))]
pub struct Engine;

#[cfg(not(feature = "llama"))]
impl Engine {
    pub fn load(_path: &std::path::Path, _gpu: GpuChoice) -> Result<Engine, EngineError> {
        Err(EngineError::Unavailable)
    }
    pub fn uses_gpu(&self) -> bool {
        false
    }
    pub fn describe(&self) -> String {
        String::new()
    }
    pub fn generate(&self, _prompt: &str, _grammar: &str, _max_tokens: usize) -> Result<String, EngineError> {
        Err(EngineError::Unavailable)
    }
}
