//! Evaluate the on-device model on sample-data questions:
//! `cargo run --release -p cw-llm --example ask_eval -- <models-dir> [model-id]`
//! Downloads the model if missing (with progress), then prints each question's plan and timing,
//! and compares with the rule-based parser.

use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::PathBuf::from(args.get(1).expect("models dir"));
    let spec = match args.get(2) {
        Some(id) => cw_llm::spec(id).expect("model id"),
        None => cw_llm::recommended(cw_llm::total_ram()),
    };
    println!("RAM {:.1} GiB → {} ({})", cw_llm::total_ram() as f64 / (1u64 << 30) as f64, spec.name, spec.size_label());
    if !cw_llm::is_installed(&dir, spec) {
        let t = Instant::now();
        let mut last = 0.0;
        cw_llm::download(spec, &dir, |p| {
            let f = p.fraction();
            if f - last >= 0.1 || p.verifying && last < 2.0 {
                println!(
                    "  {} {:.0}% ({:.1} MB/s)",
                    if p.verifying { "verifying" } else { "downloading" },
                    f * 100.0,
                    p.rate / 1e6
                );
                last = if p.verifying { 2.0 } else { f };
            }
            true
        })
        .expect("download");
        println!("downloaded and verified in {:.1}s", t.elapsed().as_secs_f64());
    }
    let t = Instant::now();
    let engine = cw_llm::Engine::load(&cw_llm::model_path(&dir, spec), cw_llm::GpuChoice::Auto).expect("load");
    println!("loaded in {:.2}s: {}", t.elapsed().as_secs_f64(), engine.describe());

    let book = cw_core::sample::build(cw_core::sample::SampleOptions::default());
    let ctx = cw_ask::Context::from_book(&book, cw_core::sample::SAMPLE_TODAY);
    let questions = [
        "What did I spend on groceries in October vs September?",
        "How much did we blow on takeout and restaurants over the summer?",
        "Which shops got the most of my money since August?",
        "Did my electricity bill go up this autumn compared with spring?",
        "How many times did I buy coffee last month?",
        "What were my five largest purchases in the last 60 days?",
        "How much came in from my job in 2026?",
        "Am I spending more on fuel lately than earlier in the year?",
        "Show me everything I bought at Parcel & Co. in October",
        "How much did the Lisbon trip cost?",
    ];
    let mut ok = 0;
    for q in questions {
        let t = Instant::now();
        let prompt = cw_ask::prompt::chat_prompt(&ctx, q);
        let grammar = cw_ask::prompt::grammar(&ctx, q);
        let out = engine.generate(&prompt, &grammar, 320);
        let ms = t.elapsed().as_millis();
        let rules = cw_ask::parse(q, &ctx);
        match out.as_deref().map_err(|e| e.to_string()).and_then(|json| cw_ask::prompt::plan_from_model_json(json)) {
            Ok(plan) => {
                let (plan, notes) = cw_ask::ground(plan, q, &ctx);
                ok += 1;
                let chosen = if rules.confidence >= cw_ask::RULES_CONFIDENT { "rules" } else { "model" };
                println!(
                    "\nQ: {q}  [{ms} ms]  → uses {chosen}\n  model: {}\n  rules: {} (confidence {:.2}){}",
                    plan.describe(),
                    rules.plan.describe(),
                    rules.confidence,
                    if notes.is_empty() { String::new() } else { format!("\n  notes: {notes:?}") }
                );
            }
            Err(e) => println!("\nQ: {q}  [{ms} ms]\n  model error: {e}\n  raw: {out:?}"),
        }
    }
    println!("\n{ok}/{} produced valid plans", questions.len());
}
