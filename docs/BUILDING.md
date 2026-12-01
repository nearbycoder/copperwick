# Building Copperwick from Source

This guide covers everything needed to build, run, test, and package Copperwick from source on **macOS**, **Windows**, and **Linux**.

Copperwick is a Rust workspace built on [Rune](https://github.com/anomalyco/rune), bundled SQLCipher (`rusqlite`), and `llama.cpp` (`llama-cpp-2`). Both this guide and GitHub Actions CI call the same helper scripts (`scripts/check.sh`, `scripts/smoke.sh`, `scripts/package-*.sh`) so local builds stay in sync with CI.

---

## 1. Prerequisites

### Rust toolchain & Rune CLI (all platforms)

Copperwick pins its Rust toolchain in [`rust-toolchain.toml`](../rust-toolchain.toml):

- **Rust:** `1.99.1` (with `rustfmt` and `clippy`, installed automatically by `rustup` when you enter the repo)
- **Pinned Rune revision:** `b36eb8295e3dba066c8423f263064e3f64cf36f8` (declared in [`Cargo.toml`](../Cargo.toml))

Install `rustup` from [rustup.rs](https://rustup.rs/) if you don't already have it, then verify the toolchain:

```sh
rustc --version   # should report rustc 1.99.1 (...)
```

Install the matching Rune CLI (optional for plain `cargo run`, required for `rune dev` hot-patching and `rune check`):

```sh
cargo install --locked --git https://github.com/anomalyco/rune --rev b36eb8295e3dba066c8423f263064e3f64cf36f8 rune-cli
rune check
```

*(Optional, for regenerating screenshots/GIFs and running documentation link checks)*:
- **ffmpeg** (PNG optimization, `docs/images/workflow.gif`, website hero videos)
- **Node.js 20+** (optional: regenerating `docs/images/social-preview.png` or building the `site/` static website)
- **Python 3** (regenerating `THIRD_PARTY_NOTICES.md` with `scripts/gen-notices.py`)
- **lychee** (checking Markdown links and anchors locally)

---

### macOS

- **OS:** macOS 12 Monterey or newer (Apple silicon `aarch64-apple-darwin` or Intel `x86_64-apple-darwin`)
- **Xcode Command Line Tools** (provides Apple Clang, Metal toolchain, `lipo`, `codesign`, `hdiutil`):
  ```sh
  xcode-select --install
  ```
- **CMake & Ninja** (for building `llama.cpp`):
  ```sh
  brew install cmake ninja
  ```
- **Universal builds (Apple silicon + Intel):** install both Rust targets if you want to run `scripts/package-macos.sh`:
  ```sh
  rustup target add aarch64-apple-darwin x86_64-apple-darwin
  ```

*(macOS uses Apple's built-in CommonCrypto for SQLCipher and Metal for `llama.cpp`, so neither OpenSSL nor the Vulkan SDK is required.)*

---

### Windows (x64)

- **OS:** Windows 10 (1903+) or Windows 11, 64-bit (`x86_64-pc-windows-msvc`)
- **Visual Studio Build Tools 2022** (or Visual Studio 2022 Community) with the **Desktop development with C++** workload, including:
  - **MSVC v143 - VS 2022 C++ x64/x86 build tools**
  - **Windows 11 SDK** (10.0.22621 or newer; Windows 10 SDK also works)
  - **C++ CMake tools for Windows**
  ```powershell
  winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.22621 --add Microsoft.VisualStudio.Component.VC.CMake.Project"
  ```
- **Git for Windows** (provides Git Bash for running the shell scripts), **CMake**, **Ninja**, **LLVM/Clang** (needed by `bindgen` for `llama-cpp-sys-2`), **NASM**, **Strawberry Perl** (required to configure bundled OpenSSL 3 for SQLCipher — Git Bash's MSYS Perl cannot configure OpenSSL), **NSIS** + **7-Zip** (only needed for packaging installers):
  ```powershell
  winget install Git.Git Kitware.CMake Ninja-build.Ninja LLVM.LLVM NASM.NASM StrawberryPerl.StrawberryPerl NSIS.NSIS 7zip.7zip
  ```
- **Optional — Vulkan SDK (`1.4.309.0`) + SPIRV-Headers** (only required if building with `--features vulkan` for GPU-accelerated on-device AI):
  1. Install the Vulkan SDK `1.4.309.0` from [vulkan.lunarg.com](https://vulkan.lunarg.com/sdk/home) (ensuring `VULKAN_SDK` is set and `glslc.exe` is on `PATH`).
  2. Build and install `SPIRV-Headers` so `llama.cpp`'s Vulkan CMake check finds it:
     ```bash
     git clone --depth 1 --branch vulkan-sdk-1.4.309.0 https://github.com/KhronosGroup/SPIRV-Headers "$TEMP/spirv-headers-src"
     cmake -S "$TEMP/spirv-headers-src" -B "$TEMP/spirv-headers-build" -DSPIRV_HEADERS_ENABLE_TESTS=OFF
     cmake --install "$TEMP/spirv-headers-build" --prefix "$TEMP/spirv-headers"
     export CMAKE_PREFIX_PATH="$TEMP/spirv-headers"
     ```
- **Important Windows environment variables** (in Git Bash before building):
  ```bash
  # Keep nested llama.cpp/Vulkan build paths under Windows' 260-char MAX_PATH limit:
  export CARGO_TARGET_DIR="C:/t"
  # Point openssl-src at Strawberry Perl rather than Git Bash's /usr/bin/perl:
  export OPENSSL_SRC_PERL="C:/Strawberry/perl/bin/perl.exe"
  ```

---

### Linux (x86_64)

- **OS:** Ubuntu 22.04+, Debian 12+, Fedora 39+, Arch Linux, or equivalent (`glibc >= 2.35`)
- **Packages:**

**Debian / Ubuntu (`apt`):**
```sh
sudo apt-get update
sudo apt-get install -y \
  build-essential pkg-config cmake ninja-build clang libclang-dev perl \
  libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev libfontconfig1-dev \
  mesa-vulkan-drivers libvulkan-dev xvfb file curl git
```

**Fedora (`dnf`):**
```sh
sudo dnf install -y \
  gcc gcc-c++ make pkgconf-pkg-config cmake ninja-build clang clang-devel perl \
  libxkbcommon-devel libxkbcommon-x11 wayland-devel fontconfig-devel \
  mesa-vulkan-drivers vulkan-loader-devel xorg-x11-server-Xvfb file curl git
```

**Arch Linux (`pacman`):**
```sh
sudo pacman -S --needed \
  base-devel pkgconf cmake ninja clang perl \
  libxkbcommon libxkbcommon-x11 wayland fontconfig \
  vulkan-icd-loader vulkan-headers mesa xorg-server-xvfb file curl git
```

- **Optional — Vulkan SDK (`1.4.309.0`) + SPIRV-Headers** (needed only for `--features vulkan`, which provides GPU-accelerated `llama.cpp` with automatic CPU fallback; Ubuntu 22.04's default apt repos do not ship a recent enough `glslc`):
  Install the LunarG Vulkan SDK (`1.4.309.0` or newer) so `glslc` is on `PATH`, and install `SPIRV-Headers` if your distro package doesn't ship `SPIRV-HeadersConfig.cmake`:
  ```sh
  git clone --depth 1 --branch vulkan-sdk-1.4.309.0 https://github.com/KhronosGroup/SPIRV-Headers /tmp/spirv-headers-src
  cmake -S /tmp/spirv-headers-src -B /tmp/spirv-headers-build -DSPIRV_HEADERS_ENABLE_TESTS=OFF
  cmake --install /tmp/spirv-headers-build --prefix /tmp/spirv-headers
  export CMAKE_PREFIX_PATH=/tmp/spirv-headers
  ```
- **For AppImage packaging only:**
  ```sh
  sudo curl -fsSL -o /usr/local/bin/appimagetool \
    https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  sudo chmod +x /usr/local/bin/appimagetool
  ```

---

## 2. Getting the code (and optional AI models)

Copperwick has **no git submodules**; all Rust and C/C++ dependencies (Rune, SQLCipher, `llama.cpp`) are fetched by Cargo during build.

```sh
git clone https://github.com/nearbycoder/copperwick.git
cd copperwick
```

### Optional on-device AI models

You do **not** need to download any model to build, test, or use Copperwick — the built-in deterministic Ask parser works out of the box. If you want to pre-fetch an Apache-2.0 Qwen3 GGUF model manually (for offline import via **Settings → On-device AI → Choose file…** or directly into `<data-folder>/models/`), use these exact pinned revisions and verify the SHA-256 checksums:

| Model | RAM tier | File & Size | Pinned URL | SHA-256 |
| --- | --- | --- | --- | --- |
| Qwen3 0.6B (`Q8_0`) | `< 8 GB` | `Qwen3-0.6B-Q8_0.gguf` (639 MB) | `https://huggingface.co/Qwen/Qwen3-0.6B-GGUF/resolve/23749fefcc72300e3a2ad315e1317431b06b590a/Qwen3-0.6B-Q8_0.gguf` | `9465e63a22add5354d9bb4b99e90117043c7124007664907259bd16d043bb031` |
| Qwen3 1.7B (`Q8_0`) | `>= 8 GB` | `Qwen3-1.7B-Q8_0.gguf` (1.83 GB) | `https://huggingface.co/Qwen/Qwen3-1.7B-GGUF/resolve/90862c4b9d2787eaed51d12237eafdfe7c5f6077/Qwen3-1.7B-Q8_0.gguf` | `061b54daade076b5d3362dac252678d17da8c68f07560be70818cace6590cb1a` |
| Qwen3 4B (`Q4_K_M`) | `>= 16 GB` | `Qwen3-4B-Q4_K_M.gguf` (2.50 GB) | `https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/bc640142c66e1fdd12af0bd68f40445458f3869b/Qwen3-4B-Q4_K_M.gguf` | `7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5` |

Example download + checksum verification:

```sh
curl -fL -o Qwen3-1.7B-Q8_0.gguf \
  https://huggingface.co/Qwen/Qwen3-1.7B-GGUF/resolve/90862c4b9d2787eaed51d12237eafdfe7c5f6077/Qwen3-1.7B-Q8_0.gguf
echo "061b54daade076b5d3362dac252678d17da8c68f07560be70818cace6590cb1a  Qwen3-1.7B-Q8_0.gguf" | shasum -a 256 -c -
```

---

## 3. Building

| Command | What it builds |
| --- | --- |
| `cargo build -p copperwick` | Fast **debug** build with Rune headless tooling enabled (`--snap`, `--tree`, `--script`) and dependencies optimized at `opt-level = 1`. |
| `cargo build --release -p copperwick` | Optimized **release** build (thin LTO, stripped symbols). |
| `cargo build --profile dist -p copperwick` | **Shipping** build (fat LTO, `codegen-units = 1`, `opt-level = "s"` for smaller installers). |
| `cargo build --release -p copperwick --features vulkan` | **Windows / Linux GPU** build: compiles `llama.cpp` with loadable Vulkan + CPU backends so machines with a Vulkan GPU get GPU acceleration and machines without one automatically fall back to CPU. |
| `cargo build --release -p copperwick --features tooling` | Release build that retains Rune's headless `--snap`/`--script` flags. |
| `scripts/package-macos.sh` | **macOS universal** build (`aarch64-apple-darwin` + `x86_64-apple-darwin`, `MACOSX_DEPLOYMENT_TARGET=12.0`), combined with `lipo` into `Copperwick.app` and `dist/Copperwick-macos-universal.dmg`. |

### GPU backend notes

- **macOS:** Metal acceleration for `llama.cpp` is compiled in automatically on macOS (`crates/cw-llm/Cargo.toml`) and enabled at runtime on Apple silicon (Intel Macs automatically use CPU).
- **Windows & Linux:** Default builds compile `llama.cpp` for CPU only (zero Vulkan SDK required). Pass `--features vulkan` to compile loadable Vulkan + CPU backends (used by release installers).
- **CUDA:** CUDA is not wired into `app/Cargo.toml` by default (release builds use Vulkan so a single Windows/Linux binary runs on NVIDIA, AMD, and Intel GPUs without bundling CUDA libraries).

---

## 4. Running from source

### Launching the app

```sh
# Standard debug run
cargo run -p copperwick

# With Rune hot-reload during UI development (requires rune-cli)
rune dev -p copperwick --features hot
```

### Environment variables & CLI flags

| Variable / Flag | Purpose |
| --- | --- |
| `COPPERWICK_HOME=/path/to/dir` | Store the ledger, settings, backups, and models in a custom directory instead of the OS default. Great for isolated testing. |
| `COPPERWICK_KEYSTORE=file` | Save the ledger key in a private `copperwick.key` file instead of touching the OS keychain/keyring. |
| `COPPERWICK_TODAY=2026-11-28` | Pin "today's date" (`YYYY-MM-DD`) for deterministic testing and captures. |
| `COPPERWICK_DEMO=1` | Hide the "You're exploring sample data" banner in headless scene renders (used for marketing/documentation screenshots). |
| `COPPERWICK_UPDATE_URL=<url>` | Override the update-manifest URL (useful for testing update checks against a local server). |
| `RUNE_PERF_WARN=0` | Silence debug-mode startup/frame timing hints on stderr. |
| `--scene <name> --snap <out.png> --size 1280x820 --scale 1 --theme light\|dark --settle` | Render any named screen (`--list-scenes`) headlessly to a PNG using a throwaway temp folder unless `COPPERWICK_HOME` is set. |

### Where logs live

Copperwick does not write hidden log files in the background — diagnostics, Rust backtraces (`RUST_BACKTRACE=1`), and Rune runtime messages go directly to **stderr/stdout** when launched from a terminal:

```sh
RUST_BACKTRACE=1 cargo run -p copperwick
```

On a packaged app, run the binary inside the bundle from a terminal to capture logs (see [docs/TROUBLESHOOTING.md](TROUBLESHOOTING.md#logs-and-filing-a-bug-report)).

### Data & config folders per OS

| OS | Default folder |
| --- | --- |
| **macOS** | `~/Library/Application Support/Copperwick` |
| **Windows** | `%APPDATA%\Copperwick` (or `Data\` beside `Copperwick.exe` if `portable.txt` exists) |
| **Linux** | `$XDG_DATA_HOME/copperwick` (defaults to `~/.local/share/copperwick`) |

### Resetting to a clean first run

Quit Copperwick, remove (or rename) your data folder, and if you used the default keychain mode, remove the keychain item `io.github.nearbycoder.Copperwick.ledger`. Even easier during development: run with a fresh `COPPERWICK_HOME`:

```sh
COPPERWICK_HOME="$(mktemp -d)" COPPERWICK_KEYSTORE=file cargo run -p copperwick
```

---

## 5. Testing & screenshot regeneration

### Run the exact CI verification suite locally

Both CI and local development run [`scripts/check.sh`](../scripts/check.sh):

```sh
scripts/check.sh
```

This runs, in order:
1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace --no-fail-fast` (covers unit tests in `cw-import`, `cw-core`, `cw-ask`, `cw-llm`, `cw-update`, `cw-keygen`, plus the headless Rune UI & accessibility tests in `app/src/tests.rs`)

To run a single crate's tests quickly:

```sh
cargo test -p cw-import    # bank parser fixture corpus
cargo test -p cw-ask       # plain-English parser & read-only SQL authorizer
cargo test -p copperwick   # headless Rune UI & accessibility tests
```

### Headless UI smoke render (all 21 scenes, light & dark)

```sh
scripts/smoke.sh
```

Renders every screen to `dist/smoke/*.png` with the real renderer and fonts and verifies each capture succeeded. (On headless Linux without a GPU, `scripts/smoke.sh` automatically selects Mesa's software Vulkan driver `lavapipe` when installed.)

### Updating documentation & website screenshots

One command regenerates every screenshot in `docs/images/`, syncs the shared copies into `site/src/media/`, builds `docs/images/workflow.gif` and the website hero videos, and rebuilds `docs/images/social-preview.png`:

```sh
scripts/screenshots.sh
```

Pass `--skip-build` if `target/debug/copperwick` is already up to date.

---

## 6. Packaging installers locally

Each OS has its own packaging script (the same scripts CI runs):

| Platform | Command | Output |
| --- | --- | --- |
| **macOS** (universal `.app` + `.dmg`) | `scripts/package-macos.sh` | `dist/macos/Copperwick.app`, `dist/Copperwick-macos-universal.dmg` |
| **Windows x64** (NSIS installer + portable ZIP) | `COPPERWICK_FEATURES=vulkan scripts/package-windows.sh` | `dist/Copperwick-windows-x64-setup.exe`, `dist/Copperwick-windows-x64-portable.zip` |
| **Linux x86_64** (AppImage + `.deb`) | `COPPERWICK_FEATURES=vulkan APPIMAGE_EXTRACT_AND_RUN=1 scripts/package-linux.sh` | `dist/Copperwick-linux-x86_64.AppImage`, `dist/copperwick_amd64.deb` |

Pass `--skip-build` to re-run only the packaging step after building `--profile dist`.

**Where signing plugs in:**
- **macOS:** set `MACOS_SIGN_IDENTITY` (and `APPLE_API_KEY_PATH`, `APPLE_API_KEY_ID`, `APPLE_API_ISSUER` for `notarytool`) before calling `scripts/package-macos.sh`. Without them, `Copperwick.app` is ad-hoc signed (`codesign --sign -`).
- **Windows:** set `WINDOWS_SIGN_CERT_PFX_BASE64` and `WINDOWS_SIGN_CERT_PASSWORD` before calling `scripts/package-windows.sh`.
- See [`RELEASE.md`](../RELEASE.md) for full signing, notarization, and update-manifest signing details.

---

## 7. Build troubleshooting (real issues & fixes)

These are real build issues encountered during Copperwick development and CI bring-up, along with their verified fixes:

1. **Windows: `llama.cpp` Vulkan shader build fails with path-too-long (`MAX_PATH` 260 characters)**
   - *Symptom:* CMake / `llama-cpp-sys-2` fails inside `target\x86_64-pc-windows-msvc\dist\build\...` when compiling Vulkan shaders.
   - *Fix:* Set a short target directory such as `export CARGO_TARGET_DIR="C:/t"` and build for the host without passing `--target`. (`scripts/package-windows.sh` already uses this convention.)

2. **Windows: `openssl-src` fails to configure OpenSSL under Git Bash**
   - *Symptom:* Building `rusqlite` / `sqlcipher` fails during OpenSSL `Configure` because Git Bash's `/usr/bin/perl` (MSYS2) emits Unix paths that MSVC rejects.
   - *Fix:* Install Strawberry Perl and export `OPENSSL_SRC_PERL` pointing to the native Windows `perl.exe` (not the one under `\Git\`), plus install `nasm` on `PATH`.

3. **Windows & Linux: `llama.cpp` Vulkan build fails looking for `SPIRV-Headers` or `glslc`**
   - *Symptom:* CMake errors with `Could not find a package configuration file provided by "SPIRV-Headers"` or missing `glslc` when building with `--features vulkan`.
   - *Fix:* Install the LunarG Vulkan SDK (`1.4.309.0`+) for `glslc`, clone/install `KhronosGroup/SPIRV-Headers` matching the SDK tag to a prefix, and set `CMAKE_PREFIX_PATH` to that prefix (see Prerequisites above).

4. **macOS universal build: missing `x86_64-apple-darwin` target**
   - *Symptom:* `scripts/package-macos.sh` fails with `can't find crate for 'core'` on `x86_64-apple-darwin`.
   - *Fix:* Run `rustup target add aarch64-apple-darwin x86_64-apple-darwin` so both Apple silicon and Intel standard libraries are installed.

5. **Linux: headless `scripts/smoke.sh` fails on a server/container without a GPU**
   - *Symptom:* `wgpu` fails to find a Vulkan adapter on headless Linux.
   - *Fix:* Install `mesa-vulkan-drivers` (which provides the CPU-based `lavapipe` ICD). `scripts/smoke.sh` automatically sets `VK_ICD_FILENAMES` to `lvp_icd.x86_64.json` when present.

6. **Windows: Visual Studio MSBuild races `vulkan-shaders-gen` (`Not a file: .../cmake_install.cmake`)**
   - *Symptom:* When building `--features vulkan` with Visual Studio MSBuild (`NUM_JOBS > 1`), `ExternalProject_Add(vulkan-shaders-gen)` occasionally runs its `install` step in parallel before its `configure` step finishes.
   - *Fix:* Wipe `target/dist/build/llama-cpp-sys-2-*/out` (or `$CARGO_TARGET_DIR/dist/build/llama-cpp-sys-2-*/out`) and re-run `cargo build ... -j 1` so `cmake --build --parallel 1` serializes MSBuild (`scripts/package-windows.sh` handles this retry automatically).

7. **Linux CI / low-disk machines: `dist` LTO build runs out of disk space**
   - *Symptom:* Linker exits with `No space left on device` when keeping both `debug` and `dist` (fat LTO) artifacts alongside `llama.cpp` CMake builds.
   - *Fix:* Ensure at least 12–15 GB of free disk space for a full debug + dist build, or run `cargo clean` before switching profiles.
