//! The prompt and grammar for the on-device model. The model may only produce JSON in the
//! [`Plan`] shape, and the grammar lists the ledger's actual category, group, account and
//! merchant names, so it can't invent one. Its output is still validated before running.

use chrono::Datelike;
use serde::Deserialize;

use crate::parse::Context;
use crate::{Filters, GroupBy, Measure, Period, Plan, Sort};

const MAX_MERCHANTS: usize = 250;

fn push_gbnf_json_string(out: &mut String, name: &str) {
    let json = serde_json::to_string(name).unwrap_or_else(|_| "\"\"".into());
    out.push('"');
    for ch in json.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(ch),
        }
    }
    out.push('"');
}

fn alternatives(names: &[String]) -> String {
    if names.is_empty() {
        return "\"\\\"\\\"\"".into(); // matches "" only; lists stay empty in practice
    }
    let cap: usize = names.iter().map(|n| n.len() + 12).sum();
    let mut out = String::with_capacity(cap);
    for (i, n) in names.iter().enumerate() {
        if i > 0 {
            out.push_str(" | ");
        }
        push_gbnf_json_string(&mut out, n);
    }
    out
}

/// The merchants the model may name: the most used, plus any mentioned in the question.
pub fn merchants_for(ctx: &Context, question: &str) -> Vec<String> {
    let q = question.to_lowercase();
    let mut out: Vec<String> = ctx.merchants.iter().take(MAX_MERCHANTS).cloned().collect();
    for m in ctx.merchants.iter().skip(MAX_MERCHANTS) {
        let first = m.split_whitespace().next().unwrap_or("");
        if first.len() >= 4 && q.contains(&first.to_lowercase()) {
            out.push(m.clone());
        }
    }
    out
}

fn grammar_with_merchants(ctx: &Context, merchants: &[String]) -> String {
    format!(
        r#"root ::= "{{" ws "\"measure\":" ws measure "," ws "\"filters\":" ws filters "," ws "\"periods\":" ws periods "," ws "\"group_by\":" ws groupby "," ws "\"limit\":" ws limit ws "}}"
measure ::= "\"spending\"" | "\"income\"" | "\"net\"" | "\"count\"" | "\"average_per_month\"" | "\"transactions\""
filters ::= "{{" ws "\"categories\":" ws catlist "," ws "\"groups\":" ws grouplist "," ws "\"merchants\":" ws merchlist "," ws "\"accounts\":" ws acctlist "," ws "\"min_amount\":" ws num "," ws "\"max_amount\":" ws num ws "}}"
catlist ::= "[" ws ( cat ( ws "," ws cat ){{0,4}} )? ws "]"
grouplist ::= "[" ws ( grp ( ws "," ws grp ){{0,2}} )? ws "]"
merchlist ::= "[" ws ( merch ( ws "," ws merch ){{0,3}} )? ws "]"
acctlist ::= "[" ws ( acct ( ws "," ws acct ){{0,2}} )? ws "]"
cat ::= {cats}
grp ::= {groups}
merch ::= {merchants}
acct ::= {accounts}
periods ::= "[" ws period ( ws "," ws period ){{0,2}} ws "]"
period ::= "{{" ws "\"label\":" ws label "," ws "\"start\":" ws date "," ws "\"end\":" ws date ws "}}"
label ::= "\"" [A-Za-z0-9 ,.&'-]{{1,40}} "\""
date ::= "\"" [12] [0-9] [0-9] [0-9] "-" [01] [0-9] "-" [0-3] [0-9] "\""
groupby ::= "null" | "\"category\"" | "\"merchant\"" | "\"month\"" | "\"account\""
limit ::= "null" | [1-9] [0-9]?
num ::= "null" | [0-9] [0-9]{{0,6}} ( "." [0-9] [0-9]? )?
ws ::= " "?
"#,
        cats = alternatives(&ctx.categories),
        groups = alternatives(&ctx.groups),
        merchants = alternatives(merchants),
        accounts = alternatives(&ctx.accounts),
    )
}

/// GBNF grammar (llama.cpp) for the plan JSON.
pub fn grammar(ctx: &Context, question: &str) -> String {
    let merchants = merchants_for(ctx, question);
    grammar_with_merchants(ctx, &merchants)
}

/// Build both the ChatML prompt and GBNF grammar, computing `merchants_for` only once.
pub fn prompt_and_grammar(ctx: &Context, question: &str) -> (String, String) {
    let merchants = merchants_for(ctx, question);
    (chat_prompt_with_merchants(ctx, question, &merchants), grammar_with_merchants(ctx, &merchants))
}

fn list(names: &[String]) -> String {
    if names.is_empty() { "(none)".into() } else { names.join("; ") }
}

/// The ChatML prompt (Qwen-style chat template) with a few examples, ending where the model
/// starts its JSON answer. Thinking is turned off with an empty think block.
pub fn chat_prompt(ctx: &Context, question: &str) -> String {
    let merchants = merchants_for(ctx, question);
    chat_prompt_with_merchants(ctx, question, &merchants)
}

fn chat_prompt_with_merchants(ctx: &Context, question: &str, merchants: &[String]) -> String {
    let today = ctx.today;
    let last_month = cw_core::Month::of(today).prev();
    let system = format!(
        "You turn a person's question about their own finances into a JSON query plan. You never answer the question yourself.\n\
Today is {today} ({weekday}).\n\
measure: \"spending\" (money out, net of refunds), \"income\", \"net\" (income minus spending, i.e. saved), \"count\" (number of transactions), \"average_per_month\", or \"transactions\" (list them).\n\
periods: one period, or two or three to compare (\"October vs September\" is two periods, newest first). Use exact dates. A month is the whole calendar month; the current month and year end today. A month name without a year means its most recent occurrence.\n\
filters: use only names from the lists below, spelled exactly. Leave a list empty unless the question names it. min_amount/max_amount bound the size of each transaction (\"over $100\" is min_amount 100).\n\
group_by: \"category\", \"merchant\", \"month\", \"account\" or null. limit: a number for \"top N\", else null.\n\
Categories: {cats}\nCategory groups: {groups}\nAccounts: {accounts}\nMerchants: {merchants}",
        weekday = today.weekday(),
        cats = list(&ctx.categories),
        groups = list(&ctx.groups),
        accounts = list(&ctx.accounts),
        merchants = list(merchants),
    );
    let lm_start = last_month.first_day();
    let lm_end = last_month.last_day();
    let pm = last_month.prev();
    let ex1_q = format!("How much did I spend eating out in {} compared to {}?", last_month.label(), pm.label());
    let restaurant = ctx
        .categories
        .iter()
        .find(|c| c.to_lowercase().contains("restaurant"))
        .cloned()
        .unwrap_or_else(|| ctx.categories.first().cloned().unwrap_or_default());
    let ex1_a = format!(
        "{{\"measure\":\"spending\",\"filters\":{{\"categories\":[{}],\"groups\":[],\"merchants\":[],\"accounts\":[],\"min_amount\":null,\"max_amount\":null}},\"periods\":[{{\"label\":\"{}\",\"start\":\"{}\",\"end\":\"{}\"}},{{\"label\":\"{}\",\"start\":\"{}\",\"end\":\"{}\"}}],\"group_by\":null,\"limit\":null}}",
        serde_json::to_string(&restaurant).unwrap_or_default(),
        last_month.label(),
        lm_start,
        lm_end,
        pm.label(),
        pm.first_day(),
        pm.last_day()
    );
    let ex2_q = "Where did most of my money go this year?";
    let ex2_a = format!(
        "{{\"measure\":\"spending\",\"filters\":{{\"categories\":[],\"groups\":[],\"merchants\":[],\"accounts\":[],\"min_amount\":null,\"max_amount\":null}},\"periods\":[{{\"label\":\"{} so far\",\"start\":\"{}-01-01\",\"end\":\"{}\"}}],\"group_by\":\"category\",\"limit\":5}}",
        today.year(),
        today.year(),
        today
    );
    format!(
        "<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{ex1_q}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n{ex1_a}<|im_end|>\n<|im_start|>user\n{ex2_q}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n{ex2_a}<|im_end|>\n<|im_start|>user\n{question}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"
    )
}

#[derive(Deserialize)]
struct ModelFilters {
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    groups: Vec<String>,
    #[serde(default)]
    merchants: Vec<String>,
    #[serde(default)]
    accounts: Vec<String>,
    #[serde(default)]
    min_amount: Option<f64>,
    #[serde(default)]
    max_amount: Option<f64>,
}

#[derive(Deserialize)]
struct ModelPlan {
    measure: Measure,
    filters: ModelFilters,
    periods: Vec<Period>,
    #[serde(default)]
    group_by: Option<GroupBy>,
    #[serde(default)]
    limit: Option<u32>,
}

/// Parse the model's JSON into a plan (validate it with `exec::validate` before running).
pub fn plan_from_model_json(json: &str) -> Result<Plan, String> {
    let start = json.find('{').ok_or("the model gave no JSON")?;
    let end = json.rfind('}').ok_or("the model's JSON was cut off")?;
    let m: ModelPlan = serde_json::from_str(&json[start..=end]).map_err(|e| e.to_string())?;
    let sort = if m.measure == Measure::Transactions { Sort::AmountDesc } else { Sort::default() };
    Ok(Plan {
        measure: m.measure,
        filters: Filters {
            categories: m.filters.categories.into_iter().filter(|s| !s.is_empty()).collect(),
            groups: m.filters.groups.into_iter().filter(|s| !s.is_empty()).collect(),
            merchants: m.filters.merchants.into_iter().filter(|s| !s.is_empty()).collect(),
            accounts: m.filters.accounts.into_iter().filter(|s| !s.is_empty()).collect(),
            text: None,
            min_amount: m.filters.min_amount,
            max_amount: m.filters.max_amount,
        },
        periods: m.periods,
        group_by: m.group_by,
        limit: m.limit,
        sort,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn ctx() -> Context {
        Context {
            today: NaiveDate::from_ymd_opt(2026, 11, 28).unwrap(),
            categories: vec!["Groceries".into(), "Restaurants".into(), "Gifts & donations".into()],
            groups: vec!["Food".into()],
            merchants: vec!["Nonna's Pizza".into(), "Fernwood \"Market\"".into()],
            accounts: vec!["Everyday Checking".into()],
        }
    }

    #[test]
    fn grammar_lists_exact_names_escaped() {
        let g = grammar(&ctx(), "pizza");
        assert!(g.contains(r#"cat ::= "\"Groceries\"" | "\"Restaurants\"" | "\"Gifts & donations\"""#), "{g}");
        assert!(g.contains(r#""\"Nonna's Pizza\"""#));
        assert!(g.contains(r#""\"Fernwood \\\"Market\\\"\"""#), "{g}");
    }

    #[test]
    fn prompt_has_examples_and_ends_at_the_answer() {
        let p = chat_prompt(&ctx(), "What did I spend on groceries in October?");
        assert!(p.contains("Today is 2026-11-28"));
        assert!(p.contains("October 2026"));
        assert!(p.ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"));
        // The examples themselves parse as plans.
        for line in p.lines().filter(|l| l.starts_with("{\"measure\"")) {
            let json = line.trim_end_matches("<|im_end|>");
            plan_from_model_json(json).unwrap();
        }
    }

    #[test]
    fn parses_model_output() {
        let json = r#"{"measure":"spending","filters":{"categories":["Groceries"],"groups":[],"merchants":[],"accounts":[],"min_amount":null,"max_amount":null},"periods":[{"label":"October 2026","start":"2026-10-01","end":"2026-10-31"}],"group_by":null,"limit":null}"#;
        let p = plan_from_model_json(json).unwrap();
        assert_eq!(p.filters.categories, vec!["Groceries"]);
        assert_eq!(p.periods[0].start, NaiveDate::from_ymd_opt(2026, 10, 1).unwrap());
        assert!(plan_from_model_json("no json here").is_err());
    }
}
