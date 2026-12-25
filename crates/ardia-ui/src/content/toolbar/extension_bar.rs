use super::{Bar, action_button, ink_for, trailing};
use crate::content::toolbar_extensions::{SlotGrid, feed_from_host};
use crate::host::UiHost;
use crate::primitives::controls::TileFace;
use crate::scale::px;
use crate::sidebar::pinned_grid::{TileInk, tile_ink_of};
use crate::sidebar::row_look;
use crate::window::chrome::Chrome;
use ardia_state::WindowId;
use ardia_theme::layout::{sidebar, toolbar};
use gpui::{AnyElement, div, prelude::*};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExtensionBarPlan {
    pub shown: usize,
    pub overflow: bool,
    pub columns: usize,
    pub rows: usize,
    pub cell_width: f32,
}

impl ExtensionBarPlan {
    pub fn of(pinned: usize, width: f32) -> Option<Self> {
        if pinned == 0 {
            return None;
        }
        let gap = sidebar::EXTENSION_GAP;
        let fit = ((width + gap) / (sidebar::EXTENSION_MIN_WIDTH + gap))
            .floor()
            .max(1.0) as usize;
        let slots = fit * sidebar::EXTENSION_ROWS;
        let overflow = pinned > slots;
        let cells = pinned.min(slots);
        let rows = cells.div_ceil(fit);
        let columns = cells.div_ceil(rows);
        let room = width - gap * (columns - 1) as f32;
        Some(ExtensionBarPlan {
            shown: cells - usize::from(overflow),
            overflow,
            columns,
            rows,
            cell_width: (room / columns as f32).clamp(0.0, sidebar::EXTENSION_MAX_WIDTH),
        })
    }

    pub fn height(&self) -> f32 {
        self.rows as f32 * (sidebar::EXTENSION_HEIGHT + sidebar::EXTENSION_GAP)
            - sidebar::EXTENSION_GAP
    }

    fn whole_width(&self, column: usize) -> f32 {
        let pitch = self.cell_width + sidebar::EXTENSION_GAP;
        let edge = |column: usize| (column as f32 * pitch).round();
        edge(column + 1) - edge(column) - sidebar::EXTENSION_GAP
    }

    fn grid(&self) -> SlotGrid {
        SlotGrid {
            columns: self.columns,
            pitch: (
                self.cell_width + sidebar::EXTENSION_GAP,
                sidebar::EXTENSION_HEIGHT + sidebar::EXTENSION_GAP,
            ),
            count: self.shown,
        }
    }
}

pub fn extension_bar_height(host: &dyn UiHost, window: &WindowId, width: f32) -> Option<f32> {
    ExtensionBarPlan::of(host.extensions(window).toolbar().len(), width).map(|plan| plan.height())
}

pub(crate) fn extension_bar(c: &Chrome, width: f32) -> Option<AnyElement> {
    let feed = feed_from_host(c.host.as_ref(), &c.window.id, c.active.map(|tab| &tab.id));
    let actions = feed.actions_of(&c.window.profile_id);
    let plan = ExtensionBarPlan::of(actions.len(), width)?;
    let grid = plan.grid();
    let TileInk {
        rest,
        hover,
        pressed,
        stroke,
    } = tile_ink_of(c.p, &row_look::tokens_of(c), false);
    let row = toolbar::ToolbarRow {
        extension_button: sidebar::EXTENSION_HEIGHT,
        button_radius: row_look::chrome_radius()
            .min(ardia_theme::tokens::capsule(sidebar::EXTENSION_HEIGHT)),
        ..super::sidebar_field_row()
    };
    let mut ink = ink_for(c, None);
    ink.hover = hover;
    ink.pressed = pressed;
    let bar = Bar {
        c,
        ink,
        row: &row,
        pressed: None,
    };
    let cell = |index: usize| TileFace {
        width: plan.whole_width(index % plan.columns),
        rest,
        stroke: stroke.unwrap_or_else(gpui::transparent_black),
    };
    let reorderable = !c.window.profile_id.is_incognito() && plan.shown > 1;
    let tab = c.active.map(|tab| &tab.id);
    let more = plan
        .overflow
        .then(|| tab.map(|tab| trailing::extensions_menu_button(&bar, tab, Some(cell(plan.shown)))))
        .flatten();
    let mut cells = actions
        .iter()
        .take(plan.shown)
        .enumerate()
        .map(|(index, action)| {
            let shift = grid.shift(&c.window.id, index);
            action_button(
                &bar,
                tab,
                action,
                (index, shift),
                reorderable,
                Some(cell(index)),
            )
        })
        .chain(more);
    let bar_element = div()
        .id("sidebar-extensions")
        .debug_selector(|| "sidebar-extensions".into())
        .flex_none()
        .w_full()
        .h(px(plan.height()))
        .mb(px(crate::window::layout::ARC_FIELD_GAP))
        .flex()
        .flex_col()
        .gap(px(sidebar::EXTENSION_GAP))
        .children((0..plan.rows).map(|_| {
            div()
                .flex()
                .gap(px(sidebar::EXTENSION_GAP))
                .children(cells.by_ref().take(plan.columns).collect::<Vec<_>>())
        }));
    Some(
        trailing::reorders(bar_element, c, move |from, moved| {
            grid.drop_target(from, moved)
        })
        .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_width_and_count_fits_the_sidebar_in_at_most_two_rows() {
        for width in 0..600 {
            let width = width as f32;
            for pinned in 1..60 {
                let plan = ExtensionBarPlan::of(pinned, width).expect("a bar");
                let cells = plan.shown + usize::from(plan.overflow);
                assert!(plan.rows <= sidebar::EXTENSION_ROWS);
                assert!(cells <= plan.columns * plan.rows);
                assert!(cells > plan.columns * (plan.rows - 1));
                assert_eq!(plan.overflow, plan.shown < pinned);
                assert!(plan.cell_width <= sidebar::EXTENSION_MAX_WIDTH);
                if width >= sidebar::EXTENSION_MIN_WIDTH {
                    let used = plan.columns as f32 * (plan.cell_width + sidebar::EXTENSION_GAP)
                        - sidebar::EXTENSION_GAP;
                    assert!(used <= width + 0.01, "{pinned} at {width}");
                    assert!(plan.cell_width >= sidebar::EXTENSION_MIN_WIDTH - 0.01);
                    let whole: f32 = (0..plan.columns)
                        .map(|column| plan.whole_width(column) + sidebar::EXTENSION_GAP)
                        .sum::<f32>()
                        - sidebar::EXTENSION_GAP;
                    assert!((whole - used).abs() <= 0.51 && whole <= width.ceil());
                }
            }
        }
        assert_eq!(ExtensionBarPlan::of(0, 200.0), None);
    }

    #[test]
    fn a_second_row_shares_the_buttons_evenly() {
        let plan = ExtensionBarPlan::of(6, 174.0).unwrap();
        assert_eq!((plan.columns, plan.rows, plan.shown), (3, 2, 6));
        let full = ExtensionBarPlan::of(11, 174.0).unwrap();
        assert_eq!((full.columns, full.shown, full.overflow), (5, 9, true));
    }
}
