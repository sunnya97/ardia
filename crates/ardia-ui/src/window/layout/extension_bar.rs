use super::{ARC_FIELD_GAP, ChromeLayout};
use crate::window::browser_window::BrowserWindowView;
use ardia_theme::layout::sidebar;

impl ChromeLayout {
    pub(crate) fn field_bottom(&self) -> f32 {
        self.first_row_top - self.extension_bar - ARC_FIELD_GAP
    }

    pub(crate) fn reserve_extension_bar(&mut self, view: &BrowserWindowView) {
        if !self.sidebar_field || !view.state.settings.extensions_below_address {
            return;
        }
        let width = (self.sidebar_width - 2.0 * sidebar::INSET).max(0.0);
        if let Some(height) = crate::content::toolbar::extension_bar_height(
            view.host.as_ref(),
            &view.window_id,
            width,
        ) {
            self.extension_bar = height + ARC_FIELD_GAP;
            self.first_row_top += self.extension_bar;
        }
    }
}
