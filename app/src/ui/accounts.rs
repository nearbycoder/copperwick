use rune::El;
use rune_kit::Kit;

use crate::state::{AccountForm, App, ValueForm};
use crate::theme::Colors;

pub fn view(_s: &App, _k: &Kit, c: &Colors, _layer: &mut Vec<El>) -> El {
    super::widgets::empty("Coming together", "This screen is being built.", None, c)
}
pub fn account_form(_s: &App, _f: &AccountForm, _k: &Kit, c: &Colors, _sub: &mut Vec<El>) -> El {
    super::widgets::body("", c)
}
pub fn value_form(_s: &App, _f: &ValueForm, _k: &Kit, c: &Colors) -> El {
    super::widgets::body("", c)
}
