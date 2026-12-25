use std::cell::RefCell;
use std::sync::Arc;

use ardia_state::{TabId, WindowId};
use gpui::{Hsla, SharedString, rgb, rgba};

use crate::content::toolbar::{ToolbarAction, ToolbarFeed};
use crate::host::UiHost;
use crate::host_data::{ExtensionList, drop_index, make_room_shift};

pub fn toolbar_actions(list: &ExtensionList, open_popup: Option<&str>) -> Vec<ToolbarAction> {
    list.toolbar()
        .into_iter()
        .map(|item| ToolbarAction {
            id: item.id.clone(),
            title: SharedString::from(item.tooltip().to_owned()),
            icon: item.icon.clone(),
            badge: (!item.badge.is_empty()).then(|| SharedString::from(item.badge.clone())),
            badge_fill: Some(badge_fill(item.badge_color.as_deref())),
            badge_ink: Some(badge_ink(
                item.badge_text_color.as_deref(),
                badge_fill(item.badge_color.as_deref()),
            )),
            enabled: item.action_enabled,
            open: open_popup == Some(item.id.as_str()),
        })
        .collect()
}

pub fn parse_color(text: &str) -> Option<Hsla> {
    let hex = text.trim().strip_prefix('#')?;
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some(rgb(value).into()),
        8 => Some(rgba(value).into()),
        _ => None,
    }
}

pub fn badge_fill(color: Option<&str>) -> Hsla {
    color
        .and_then(parse_color)
        .filter(|fill| *fill != crate::primitives::theme_bridge::hsla(ardia_theme::tokens::SHADE))
        .unwrap_or_else(|| {
            crate::primitives::theme_bridge::hsla(
                ardia_theme::tokens::system::EXTENSION_BADGE_FALLBACK,
            )
        })
}

pub fn badge_ink(color: Option<&str>, fill: Hsla) -> Hsla {
    color.and_then(parse_color).unwrap_or_else(|| {
        crate::primitives::theme_bridge::neutral_ink(
            !crate::primitives::theme_bridge::theme_color(fill)
                .opaque()
                .is_light(),
        )
    })
}

pub fn feed_from_host(host: &dyn UiHost, window: &WindowId, active: Option<&TabId>) -> ToolbarFeed {
    let list = host.extensions(window);
    let popup = host.extension_popup(window);
    let actions = toolbar_actions(&list, popup.as_ref().map(|p| p.extension_id.as_str()));
    let mut feed = ToolbarFeed::default();
    let shown_profile = host
        .store()
        .read(|state| state.window(window.as_str()).map(|w| w.profile_id.clone()))
        .or(list.profile);
    if let Some(profile) = shown_profile {
        feed.actions.insert(profile, Arc::from(actions));
    }
    if let Some(tab) = active
        && host.casting(window)
    {
        feed.casting.insert(tab.clone());
    }
    feed
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExtensionDrag {
    pub window: WindowId,
    pub id: String,
    pub from: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct DragState {
    window: WindowId,
    id: String,
    from: usize,
    start: Option<(f32, f32)>,
    moved: (f32, f32),
}

thread_local! {
    static DRAG: RefCell<Option<DragState>> = const { RefCell::new(None) };
}

pub fn drag_started(window: &WindowId, id: &str, from: usize) {
    DRAG.with(|drag| {
        *drag.borrow_mut() = Some(DragState {
            window: window.clone(),
            id: id.to_owned(),
            from,
            start: None,
            moved: (0.0, 0.0),
        })
    });
}

pub fn drag_moved((x, y): (f32, f32)) {
    DRAG.with(|drag| {
        if let Some(state) = drag.borrow_mut().as_mut() {
            let start = *state.start.get_or_insert((x, y));
            state.moved = (x - start.0, y - start.1);
        }
    });
}

pub fn drag_of(window: &WindowId) -> Option<(String, usize, (f32, f32))> {
    DRAG.with(|drag| {
        drag.borrow()
            .as_ref()
            .filter(|state| &state.window == window)
            .map(|state| (state.id.clone(), state.from, state.moved))
    })
}

pub fn drag_ended() -> Option<(String, usize, (f32, f32))> {
    DRAG.with(|drag| {
        drag.borrow_mut()
            .take()
            .map(|state| (state.id, state.from, state.moved))
    })
}

pub fn slot_shift(window: &WindowId, index: usize, pitch: f32, count: usize) -> f32 {
    match drag_of(window) {
        Some((_, from, (dx, _))) if from == index => {
            let lowest = -(from as f32) * pitch;
            let highest =
                (count.saturating_sub(1) - from.min(count.saturating_sub(1))) as f32 * pitch;
            dx.clamp(lowest, highest)
        }
        Some((_, from, (dx, _))) => make_room_shift(index, Some((from, dx)), pitch, count),
        None => 0.0,
    }
}

pub fn drop_target(from: usize, dx: f32, pitch: f32, count: usize) -> Option<usize> {
    let to = drop_index(from, dx, pitch, count);
    (to != from).then_some(to)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotGrid {
    pub columns: usize,
    pub pitch: (f32, f32),
    pub count: usize,
}

impl SlotGrid {
    fn place(&self, index: usize) -> (f32, f32) {
        let columns = self.columns.max(1);
        (
            (index % columns) as f32 * self.pitch.0,
            (index / columns) as f32 * self.pitch.1,
        )
    }

    fn landing(&self, from: usize, (dx, dy): (f32, f32)) -> usize {
        let columns = self.columns.max(1);
        let column = drop_index(from % columns, dx, self.pitch.0, columns);
        let row = drop_index(
            from / columns,
            dy,
            self.pitch.1,
            self.count.div_ceil(columns),
        );
        (row * columns + column).min(self.count.saturating_sub(1))
    }

    pub fn drop_target(&self, from: usize, moved: (f32, f32)) -> Option<usize> {
        let to = self.landing(from, moved);
        (to != from).then_some(to)
    }

    pub fn shift(&self, window: &WindowId, index: usize) -> (f32, f32) {
        let Some((_, from, moved)) = drag_of(window) else {
            return (0.0, 0.0);
        };
        let here = self.place(index);
        if from == index {
            let right = self.columns.min(self.count).saturating_sub(1) as f32 * self.pitch.0;
            let bottom = self.place(self.count.saturating_sub(1)).1;
            return (
                (here.0 + moved.0).clamp(0.0, right.max(here.0)) - here.0,
                (here.1 + moved.1).clamp(0.0, bottom.max(here.1)) - here.1,
            );
        }
        let to = self.landing(from, moved);
        let seat = if from < index && index <= to {
            index - 1
        } else if to <= index && index < from {
            index + 1
        } else {
            index
        };
        let there = self.place(seat);
        (there.0 - here.0, there.1 - here.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_data::ExtensionItem;

    fn item(id: &str, pinned: Option<u32>, badge: &str) -> ExtensionItem {
        ExtensionItem {
            id: id.to_owned(),
            name: id.to_uppercase(),
            enabled: true,
            pinned: pinned.is_some(),
            pinned_index: pinned,
            has_action: true,
            badge: badge.to_owned(),
            ..ExtensionItem::default()
        }
    }

    #[test]
    fn pinned_extensions_become_toolbar_actions_in_pin_order() {
        let list = ExtensionList {
            profile: None,
            loaded: true,
            items: Arc::new(vec![
                item("b", Some(1), ""),
                item("hidden", None, ""),
                item("a", Some(0), "3"),
            ]),
        };
        let actions = toolbar_actions(&list, Some("b"));
        let ids: Vec<&str> = actions.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(actions[0].badge.as_deref(), Some("3"));
        assert!(!actions[0].open);
        assert!(actions[1].open);
        assert!(actions[1].badge.is_none());
    }

    #[test]
    fn dragging_moves_a_button_and_makes_room_like_the_old_toolbar() {
        let window = WindowId::new("w");
        drag_started(&window, "b", 1);
        drag_moved((100.0, 8.0));
        drag_moved((160.0, 8.0));
        assert_eq!(slot_shift(&window, 1, 30.0, 3), 30.0);
        assert_eq!(slot_shift(&window, 2, 30.0, 3), -30.0);
        assert_eq!(slot_shift(&window, 0, 30.0, 3), 0.0);
        assert_eq!(slot_shift(&WindowId::new("other"), 2, 30.0, 3), 0.0);
        let (id, from, (dx, _)) = drag_ended().unwrap();
        assert_eq!((id.as_str(), from), ("b", 1));
        assert_eq!(drop_target(from, dx, 30.0, 3), Some(2));
        assert_eq!(drop_target(1, 4.0, 30.0, 3), None);
        assert!(drag_ended().is_none());
    }

    #[test]
    fn dragging_across_wrapped_rows_moves_every_button_between_by_one_seat() {
        for columns in 1..=5 {
            for count in 1..=10 {
                let grid = SlotGrid {
                    columns,
                    pitch: (34.0, 32.0),
                    count,
                };
                for from in 0..count {
                    for wanted in 0..count {
                        let window = WindowId::new("grid");
                        let (start, end) = (grid.place(from), grid.place(wanted));
                        let moved = (end.0 - start.0, end.1 - start.1);
                        drag_started(&window, "x", from);
                        drag_moved((0.0, 0.0));
                        drag_moved(moved);
                        let mut seats: Vec<(i32, i32)> = (0..count)
                            .map(|index| {
                                let place = grid.place(index);
                                let shift = grid.shift(&window, index);
                                ((place.0 + shift.0) as i32, (place.1 + shift.1) as i32)
                            })
                            .collect();
                        assert_eq!(seats[from], (end.0 as i32, end.1 as i32));
                        seats.sort_unstable();
                        seats.dedup();
                        assert_eq!(seats.len(), count, "no two buttons share a seat");
                        assert_eq!(
                            grid.drop_target(from, moved),
                            (wanted != from).then_some(wanted)
                        );
                        drag_ended();
                    }
                }
            }
        }
    }

    #[test]
    fn badges_use_the_extension_colour_or_the_old_grey() {
        let grey = crate::primitives::theme_bridge::hsla(
            ardia_theme::tokens::system::EXTENSION_BADGE_FALLBACK,
        );
        assert_eq!(badge_fill(None), grey);
        assert_eq!(badge_fill(Some("#000000")), grey);
        assert_eq!(badge_fill(Some("not a colour")), grey);
        assert_eq!(badge_fill(Some("#FF0000")), Hsla::from(rgb(0xFF0000)));
        assert_eq!(badge_ink(None, rgb(0xFFFF00).into()), gpui::black());
        assert_eq!(badge_ink(None, rgb(0x777777).into()), gpui::black());
        assert_eq!(badge_ink(None, grey), gpui::white());
        assert_eq!(badge_ink(Some("#00FF00"), grey), Hsla::from(rgb(0x00FF00)));
    }
}
