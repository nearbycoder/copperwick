use rune::El;
use rune_kit::Kit;

use crate::state::{App, NameForm, RuleForm};
use crate::theme::Colors;

pub fn view(_s: &App, _k: &Kit, c: &Colors, _layer: &mut Vec<El>) -> El {
    super::widgets::empty("Coming together", "This screen is being built.", None, c)
}
pub fn rule_form(_s: &App, _f: &RuleForm, _k: &Kit, c: &Colors, _sub: &mut Vec<El>) -> El {
    super::widgets::body("", c)
}
pub fn category_form(_s: &App, _f: &NameForm, _k: &Kit, c: &Colors, _sub: &mut Vec<El>) -> El {
    super::widgets::body("", c)
}
