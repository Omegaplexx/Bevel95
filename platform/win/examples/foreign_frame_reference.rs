//! Read-only visual reference: the actual Hearts form in Bevel95's own host.
//! No scores, settings, audio or game state are saved by this comparison window.
use bevel_core::hearts::{
    art,
    state::Speed,
    table::{HeartsWindow, Part},
};
use bevel_core::scale::Scale;
use bevel_core::theme::Era;
use bevel_winkit::kit::{self, Hosted, Kind};
struct Reference(HeartsWindow);
impl Hosted for Reference {
    type F = HeartsWindow;
    fn form(&self) -> &HeartsWindow {
        &self.0
    }
    fn form_mut(&mut self) -> &mut HeartsWindow {
        &mut self.0
    }
    fn activate(part: Part) {
        if part == Part::Close {
            kit::close::<Self>();
        }
    }
}
fn main() {
    bevel_winkit::look::dpi_aware();
    let scale = Scale::from_quarters(std::env::args().nth(1).and_then(|s| s.parse::<i32>().ok()).unwrap_or(6));
    let era = Era::Win98;
    let form =
        HeartsWindow::new(era, ["Player", "Pauline", "Michele", "Ben"].map(str::to_string), Speed::Normal, false, 1);
    let kind = Kind::Program { small: Some(art::icon(era, 16)), big: Some(art::icon(era, 32)) };
    if kit::open_as(kind, Reference(form), bevel_winkit::look::for_era(era, scale), |_, _| (110, 90)).is_some() {
        kit::run_until_closed::<Reference>();
    }
}
