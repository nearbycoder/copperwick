use rune::El;
use rune_kit::Kit;

use crate::state::App;
use crate::theme::Colors;

pub fn view(_s: &App, _k: &Kit, c: &Colors, _layer: &mut Vec<El>) -> El {
    super::widgets::empty("Coming together", "This screen is being built.", None, c)
}
pub fn on_model_plan(_s: &mut App, _q: String, _r: Result<String, String>, _ms: u128) {}
pub fn submit_question(_s: &mut App, _q: &str) {}
