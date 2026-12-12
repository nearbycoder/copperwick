//! Categories, rules and payees.

use cw_core::model::*;
use cw_core::{Command, format_minor};
use rune::{El, TextEdit, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Field, Kit, Select, TextInput};

use super::dialogs::{buttons, close, error_line};
use super::widgets as w;
use crate::state::*;
use crate::theme::{Colors, ty};

const FIELDS: [(&str, MatchField); 3] =
    [("Payee", MatchField::Payee), ("Bank description", MatchField::Raw), ("Memo", MatchField::Memo)];
const OPS: [(&str, MatchOp); 4] = [
    ("contains", MatchOp::Contains),
    ("is", MatchOp::Equals),
    ("starts with", MatchOp::StartsWith),
    ("matches pattern", MatchOp::Regex),
];

pub fn new_rule(s: &mut App, value: &str, category: Option<Id>) {
    let mut v = TextEdit::new(value);
    v.focused = value.is_empty();
    s.dialog = Some(Dialog::Rule(RuleForm {
        id: None,
        field: MatchField::Payee,
        op: MatchOp::Contains,
        value: v,
        category,
        rename: TextEdit::new(""),
        apply_existing: true,
        error: None,
    }));
}

fn edit_rule(s: &mut App, id: Id) {
    let Some(r) = s.book.rules.iter().find(|r| r.id == id).cloned() else { return };
    s.dialog = Some(Dialog::Rule(RuleForm {
        id: Some(id),
        field: r.field,
        op: r.op,
        value: TextEdit::new(r.value.clone()),
        category: r.set_category_id,
        rename: TextEdit::new(r.set_payee.clone().unwrap_or_default()),
        apply_existing: false,
        error: None,
    }));
}

fn form_rule(f: &RuleForm, id: Id) -> Rule {
    Rule {
        id,
        enabled: true,
        priority: 0,
        field: f.field,
        op: f.op,
        value: f.value.text.trim().to_string(),
        amount_min: None,
        amount_max: None,
        account_id: None,
        set_category_id: f.category,
        set_payee: Some(f.rename.text.trim().to_string()).filter(|x| !x.is_empty()),
    }
}

fn save_rule(s: &mut App) {
    let Some(Dialog::Rule(f)) = &s.dialog else { return };
    let f = f.clone();
    let err = |s: &mut App, m: &str| {
        if let Some(Dialog::Rule(f)) = &mut s.dialog {
            f.error = Some(m.into());
        }
    };
    if f.value.text.trim().is_empty() {
        return err(s, "Type what to look for.");
    }
    if f.category.is_none() && f.rename.text.trim().is_empty() {
        return err(s, "Choose a category to set, or a new payee name.");
    }
    if f.op == MatchOp::Regex && cw_core::rules::validate_regex(&f.value.text).is_err() {
        return err(s, "That pattern isn't valid.");
    }
    let rule = form_rule(&f, f.id.unwrap_or(0));
    let ok = if f.id.is_some() { s.exec(Command::UpdateRule(rule)) } else { s.exec(Command::AddRule(rule)) };
    if !ok {
        return;
    }
    if f.apply_existing {
        let ids: Vec<Id> = s.book.txns.iter().map(|t| t.id).collect();
        let cs = cw_core::rules::apply(&s.book, &ids, false);
        let n = cs.0.iter().filter(|c| matches!(c, cw_core::Change::Txn(_))).count();
        if n > 0 {
            s.exec(Command::Raw { label: "Apply rule".into(), changes: cs });
            s.toast(format!("The rule updated {n} transaction{}", if n == 1 { "" } else { "s" }), ToastKind::Success);
        }
    }
    close(s);
}

fn rule_edit(s: &mut App, which: u8) -> &mut TextEdit {
    match &mut s.dialog {
        Some(Dialog::Rule(f)) => {
            if which == 0 {
                &mut f.value
            } else {
                &mut f.rename
            }
        }
        Some(Dialog::Category(f)) => &mut f.name,
        _ => &mut s.ask.input,
    }
}

pub fn rule_form(s: &App, f: &RuleForm, k: &Kit, c: &Colors, sub: &mut Vec<El>) -> El {
    let field_labels: Vec<&str> = FIELDS.iter().map(|x| x.0).collect();
    let op_labels: Vec<&str> = OPS.iter().map(|x| x.0).collect();
    let fcur = FIELDS.iter().find(|x| x.1 == f.field).map(|x| x.0).unwrap_or("Payee");
    let ocur = OPS.iter().find(|x| x.1 == f.op).map(|x| x.0).unwrap_or("contains");
    let cats: Vec<String> = std::iter::once("Don't change".to_string())
        .chain(s.book.categories_ordered().iter().filter(|c| !c.hidden).map(|c| c.name.clone()))
        .collect();
    let ccur =
        f.category.and_then(|id| s.book.category(id)).map(|c| c.name.clone()).unwrap_or_else(|| "Don't change".into());
    let toggle = |key: &'static str| {
        move |s: &mut App| s.open_popup = if s.open_popup.as_deref() == Some(key) { None } else { Some(key.into()) }
    };
    let when = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(text("When").font(ty::BODY).color(c.ink_soft))
        .child(
            Select::new("rule-field", &field_labels)
                .current(Some(fcur))
                .open(s.open_popup.as_deref() == Some("rule-field"))
                .width(160.0)
                .label("Field")
                .on_toggle(toggle("rule-field"))
                .on_close(|s: &mut App| s.open_popup = None)
                .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
                    if let Some(Dialog::Rule(f)) = &mut s.dialog
                        && let Some(x) = FIELDS.iter().find(|x| x.0 == v)
                    {
                        f.field = x.1;
                    }
                    s.open_popup = None;
                })
                .build(k, sub),
        )
        .child(
            Select::new("rule-op", &op_labels)
                .current(Some(ocur))
                .open(s.open_popup.as_deref() == Some("rule-op"))
                .width(150.0)
                .label("Match")
                .on_toggle(toggle("rule-op"))
                .on_close(|s: &mut App| s.open_popup = None)
                .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
                    if let Some(Dialog::Rule(f)) = &mut s.dialog
                        && let Some(x) = OPS.iter().find(|x| x.0 == v)
                    {
                        f.op = x.1;
                    }
                    s.open_popup = None;
                })
                .build(k, sub),
        );
    let mut form = col()
        .w_full()
        .gap(12.0)
        .child(when)
        .child(
            TextInput::new(&f.value)
                .label("Text to match")
                .placeholder("e.g. FERNWOOD")
                .width(None)
                .on_edit(|s: &mut App| rule_edit(s, 0))
                .build(k)
                .key("rule-value"),
        )
        .child(
            Field::new()
                .label("Set category")
                .control(
                    Select::new("rule-category", &cats)
                        .current(Some(&ccur))
                        .open(s.open_popup.as_deref() == Some("rule-category"))
                        .fill()
                        .label("Set category")
                        .on_toggle(toggle("rule-category"))
                        .on_close(|s: &mut App| s.open_popup = None)
                        .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
                            let id = s.book.category_named(v).map(|c| c.id);
                            if let Some(Dialog::Rule(f)) = &mut s.dialog {
                                f.category = id;
                            }
                            s.open_popup = None;
                        })
                        .build(k, sub),
                )
                .build(k),
        )
        .child(
            Field::new()
                .label("Rename payee to (optional)")
                .control(
                    TextInput::new(&f.rename)
                        .label("New payee name")
                        .width(None)
                        .on_edit(|s: &mut App| rule_edit(s, 1))
                        .build(k)
                        .key("rule-rename"),
                )
                .build(k),
        );
    if f.id.is_none() {
        form = form.child(
            Checkbox::new(f.apply_existing)
                .label("Also apply to transactions already in the ledger")
                .on_toggle(|s: &mut App| {
                    if let Some(Dialog::Rule(f)) = &mut s.dialog {
                        f.apply_existing = !f.apply_existing;
                    }
                })
                .build(k),
        );
    }
    // Live preview.
    if !f.value.text.trim().is_empty() {
        let probe = form_rule(f, 0);
        let (n, sample) = cw_core::rules::preview(&s.book, &probe, 4);
        let mut p = col()
            .gap(4.0)
            .padding(12.0)
            .radius(10.0)
            .fill(c.well)
            .child(w::label(format!("Matches {n} transaction{}", if n == 1 { "" } else { "s" }), c));
        for t in sample {
            p = p.child(
                row()
                    .w_full()
                    .justify_between()
                    .child(text(s.book.payee_name(t).to_string()).font(ty::SMALL).color(c.ink).truncate())
                    .child(
                        text(format_minor(t.amount, s.book.account_currency(t.account_id)))
                            .font(ty::MONEY_SMALL)
                            .color(c.ink_soft),
                    ),
            );
        }
        form = form.child(p);
    }
    if let Some(e) = error_line(&f.error, c) {
        form = form.child(e);
    }
    let mut btns = vec![];
    if let Some(id) = f.id {
        btns.push(
            Button::new("Delete")
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut App| s.dialog = Some(Dialog::Confirm(Confirm::DeleteRule(id))))
                .build(k),
        );
    }
    btns.push(el().grow(1.0));
    btns.push(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(close).build(k));
    btns.push(Button::new("Save rule").variant(ButtonVariant::Contrast).on_press(save_rule).build(k).key("rule-save"));
    form.child(buttons(btns))
}

fn save_category(s: &mut App) {
    let Some(Dialog::Category(f)) = &s.dialog else { return };
    let f = f.clone();
    let name = f.name.text.trim().to_string();
    let ok = match f.id {
        Some(id) => match s.book.category(id).cloned() {
            Some(c) => s.exec(Command::UpdateCategory(Category { name, ..c })),
            None => false,
        },
        None => match f.group {
            Some(g) => s.exec(Command::AddCategory { group_id: g, name }),
            None => false,
        },
    };
    if ok {
        close(s);
    }
}

pub fn category_form(s: &App, f: &NameForm, k: &Kit, c: &Colors, sub: &mut Vec<El>) -> El {
    let mut form = col().w_full().gap(12.0).child(
        Field::new()
            .label("Name")
            .control(
                TextInput::new(&f.name)
                    .label("Category name")
                    .width(None)
                    .on_edit(|s: &mut App| rule_edit(s, 0))
                    .on_submit(|s: &mut App, _: &mut Tx| save_category(s))
                    .build(k)
                    .key("cat-name"),
            )
            .build(k),
    );
    if f.id.is_none() {
        let groups: Vec<String> = s.book.groups.iter().map(|g| g.name.clone()).collect();
        let current = f.group.and_then(|id| s.book.group(id)).map(|g| g.name.clone());
        form = form.child(
            Field::new()
                .label("Group")
                .control(
                    Select::new("cat-group", &groups)
                        .current(current.as_deref())
                        .open(s.open_popup.as_deref() == Some("cat-group"))
                        .fill()
                        .label("Group")
                        .on_toggle(|s: &mut App| {
                            s.open_popup = if s.open_popup.as_deref() == Some("cat-group") {
                                None
                            } else {
                                Some("cat-group".into())
                            }
                        })
                        .on_close(|s: &mut App| s.open_popup = None)
                        .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
                            let id = s.book.groups.iter().find(|g| g.name == v).map(|g| g.id);
                            if let Some(Dialog::Category(f)) = &mut s.dialog {
                                f.group = id;
                            }
                            s.open_popup = None;
                        })
                        .build(k, sub),
                )
                .build(k),
        );
    }
    if let Some(e) = error_line(&f.error, c) {
        form = form.child(e);
    }
    form.child(buttons(vec![
        Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(close).build(k),
        Button::new("Save").variant(ButtonVariant::Contrast).on_press(save_category).build(k).key("cat-save"),
    ]))
}

pub fn view(s: &App, k: &Kit, c: &Colors, _layer: &mut Vec<El>) -> El {
    // Categories by group, with cached 3-month spending from `Derived`.
    let spent = &s.d.cat_3m_spending;
    let mut cats = w::card(c).key("categories-card").child(
        row()
            .w_full()
            .justify_between()
            .center_y()
            .child(w::label("Categories", c))
            .child(w::small("Last 3 months", c)),
    );
    for g in &s.book.groups {
        let gid = g.id;
        cats = cats.child(
            row()
                .w_full()
                .pt(10.0)
                .pb(4.0)
                .justify_between()
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], c.rule_strong)
                .child(text(g.name.clone()).font(ty::HEADING).color(c.ink))
                .child(
                    Button::new("Add")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut App| {
                            let mut name = TextEdit::new("");
                            name.focused = true;
                            s.dialog =
                                Some(Dialog::Category(NameForm { id: None, group: Some(gid), name, error: None }));
                        })
                        .build(k)
                        .key(format!("add-cat-{gid}")),
                ),
        );
        for cat in s.book.categories.iter().filter(|c| c.group_id == g.id) {
            let id = cat.id;
            let (amt, n) = spent.get(&Some(id)).copied().unwrap_or((0, 0));
            cats = cats.child(w::ledger_line(
                text(cat.name.clone()).font(ty::BODY).color(if cat.hidden { c.ink_faint } else { c.ink }).truncate(),
                row()
                    .gap(8.0)
                    .center_y()
                    .child(w::small(
                        if n > 0 { format!("{} · {n}×", format_minor(amt, s.currency())) } else { String::new() },
                        c,
                    ))
                    .child(
                        Button::new("Rename")
                            .variant(ButtonVariant::Ghost)
                            .control_size(ControlSize::Small)
                            .on_press(move |s: &mut App| {
                                let name = s.book.category(id).map(|c| c.name.clone()).unwrap_or_default();
                                s.dialog = Some(Dialog::Category(NameForm {
                                    id: Some(id),
                                    group: None,
                                    name: TextEdit::new(name),
                                    error: None,
                                }));
                            })
                            .build(k)
                            .key(format!("rename-cat-{id}")),
                    )
                    .child(
                        Button::new("Delete")
                            .variant(ButtonVariant::Ghost)
                            .control_size(ControlSize::Small)
                            .on_press(move |s: &mut App| {
                                s.dialog = Some(Dialog::Confirm(Confirm::DeleteCategory(id)));
                            })
                            .build(k)
                            .key(format!("delete-cat-{id}")),
                    ),
                c,
            ));
        }
    }

    let mut rules = w::card(c).key("rules-card").child(
        row().w_full().justify_between().center_y().child(w::label("Rules", c)).child(
            Button::new("New rule")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut App| new_rule(s, "", None))
                .build(k)
                .key("new-rule"),
        ),
    );
    if s.book.rules.is_empty() {
        rules = rules.child(w::body("Rules categorize or rename matching transactions on every import, before the on-device categorizer. Most people need only a few.", c));
    }
    for r in &s.book.rules {
        let id = r.id;
        let field = FIELDS.iter().find(|x| x.1 == r.field).map(|x| x.0).unwrap_or("Payee");
        let op = OPS.iter().find(|x| x.1 == r.op).map(|x| x.0).unwrap_or("contains");
        let mut then = vec![];
        if let Some(cid) = r.set_category_id {
            then.push(format!("set {}", s.book.category_name(Some(cid))));
        }
        if let Some(p) = &r.set_payee {
            then.push(format!("rename to {p}"));
        }
        let n = s.d.rule_matches.get(&id).copied().unwrap_or(0);
        rules = rules.child(w::ledger_line(
            col()
                .gap(3.0)
                .min_w(0.0)
                .child(text(format!("{field} {op} “{}”", r.value)).font(ty::BODY_MEDIUM).color(c.ink).wrap())
                .child(w::small(format!("then {} · matches {n}", then.join(" and ")), c).wrap()),
            Button::new("Edit")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut App| edit_rule(s, id))
                .build(k)
                .key(format!("edit-rule-{id}")),
            c,
        ));
    }

    // Learning: what the categorizer knows.
    let learn = w::card(c)
        .key("learning-card")
        .child(w::label("On-device categorizer", c))
        .child(w::body(format!(
            "Learned from {} of your choices. Every time you change a category, Copperwick remembers that merchant and gets better at similar ones. Nothing is sent anywhere.",
            s.cats.learned
        ), c))
        .child(row().gap(10.0).child(Button::new("Re-check uncategorized").variant(ButtonVariant::Neutral).control_size(ControlSize::Small).on_press(|s: &mut App| {
            let ids: Vec<Id> = s.book.txns.iter().filter(|t| t.category_id.is_none()).map(|t| t.id).collect();
            let mut cs = cw_core::rules::apply(&s.book, &ids, false);
            // Track any transactions updated by rules without cloning the entire Book.
            let mut new_payees: std::collections::HashMap<Id, String> = std::collections::HashMap::new();
            let mut rule_categorized: std::collections::HashSet<Id> = std::collections::HashSet::new();
            let mut rule_renamed_slot: std::collections::HashMap<Id, usize> = std::collections::HashMap::new();
            for (idx, c) in cs.0.iter().enumerate() {
                match c {
                    cw_core::Change::Payee(p) => {
                        new_payees.insert(p.id, p.name.clone());
                    }
                    cw_core::Change::Txn(t) => {
                        if t.category_id.is_some() {
                            rule_categorized.insert(t.id);
                        } else {
                            rule_renamed_slot.insert(t.id, idx);
                        }
                    }
                    _ => {}
                }
            }
            let remaining: Vec<Id> = ids
                .into_iter()
                .filter(|id| !rule_categorized.contains(id) && !rule_renamed_slot.contains_key(id))
                .collect();
            cs.extend(s.cats.categorize(&s.book, &remaining, cw_core::categorize::AUTO_THRESHOLD));
            for slot in rule_renamed_slot.into_values() {
                if let Some(cw_core::Change::Txn(t)) = cs.0.get_mut(slot)
                    && !t.is_transfer()
                    && !t.is_split()
                {
                    let payee = t
                        .payee_id
                        .and_then(|pid| new_payees.get(&pid).map(String::as_str).or_else(|| s.book.payee(pid).map(|p| p.name.as_str())))
                        .unwrap_or(t.raw_payee.as_str());
                    if let Some(p) = s.cats.predict(payee, &t.raw_payee, &t.memo, t.amount)
                        && p.confidence >= cw_core::categorize::AUTO_THRESHOLD
                        && s.book.category(p.category_id).is_some()
                    {
                        t.category_id = Some(p.category_id);
                        t.category_source = CategorySource::Ai;
                        t.category_confidence = Some(p.confidence);
                    }
                }
            }
            let n = cs.0.iter().filter(|c| matches!(c, cw_core::Change::Txn(_))).count();
            if s.exec(Command::Raw { label: "Categorize".into(), changes: cs }) {
                s.toast(format!("Categorized {n} transaction{}", if n == 1 { "" } else { "s" }), ToastKind::Success);
            }
        }).build(k).key("recheck")));

    col().key("organize").w_full().gap(16.0).child(
        el().w_full()
            .auto_fit_columns(360.0)
            .gap(16.0)
            .items_start()
            .child(cats)
            .child(col().w_full().min_w(0.0).gap(16.0).child(rules).child(learn)),
    )
}
