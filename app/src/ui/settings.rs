use rune::El;
use rune_kit::Kit;

use crate::state::{App, PassForm, RateForm};
use crate::theme::Colors;

pub fn view(_s: &App, _k: &Kit, c: &Colors, _layer: &mut Vec<El>) -> El {
    super::widgets::empty("Coming together", "This screen is being built.", None, c)
}
pub fn rate_form(_s: &App, _f: &RateForm, _k: &Kit, c: &Colors) -> El {
    super::widgets::body("", c)
}
pub fn passphrase_form(_s: &App, _f: &PassForm, _k: &Kit, c: &Colors) -> El {
    super::widgets::body("", c)
}
