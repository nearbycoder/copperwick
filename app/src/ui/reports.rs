use rune::El;
use rune_kit::Kit;

use crate::state::App;
use crate::theme::Colors;

pub fn view(_s: &App, _k: &Kit, c: &Colors, _layer: &mut Vec<El>) -> El {
    super::widgets::empty("Coming together", "This screen is being built.", None, c)
}
