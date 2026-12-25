use ardia_state::settings::SettingsPatch;
use gpui::{Modifiers, MouseButton, TestAppContext, point, px};

use super::support::{Browser, setting};
use crate::host_data::ExtensionItem;
use crate::mock::HostCall;

fn pinned(index: usize) -> ExtensionItem {
    ExtensionItem {
        id: format!("ext{index}"),
        name: format!("Extension {index}"),
        enabled: true,
        pinned: true,
        pinned_index: Some(index as u32),
        has_action: true,
        badge: if index == 0 {
            "12".into()
        } else {
            String::new()
        },
        ..ExtensionItem::default()
    }
}

fn button(index: usize) -> &'static str {
    Box::leak(format!("toolbar-action:ext{index}").into_boxed_str())
}

fn open_with(cx: &mut TestAppContext, count: usize, below: bool) -> Browser {
    let browser = Browser::open_with(cx, |host| {
        host.set_extensions((0..count).map(pinned).collect());
    });
    browser.new_tab(cx, "https://example.com/");
    browser.patch(
        cx,
        SettingsPatch::new()
            .set("addressBar", "sidebar")
            .set("addressBarButtons", "always")
            .set("sidebarWidth", 230)
            .set("extensionsBelowAddress", below),
    );
    browser.redraw(cx);
    browser
}

#[gpui::test]
fn pinned_extensions_stay_in_the_field_until_the_row_is_turned_on(cx: &mut TestAppContext) {
    let browser = open_with(cx, 1, false);
    let field = browser.drawn(cx, "arc-address");
    let list = browser.drawn(cx, "sidebar-list");
    assert!(browser.bounds(cx, "sidebar-extensions").is_none());
    assert!(browser.drawn(cx, button(0)).bottom() <= field.bottom());
    setting(&browser, cx, "extensionsBelowAddress", true);
    let bar = browser.drawn(cx, "sidebar-extensions");
    assert_eq!(
        browser.drawn(cx, "arc-address"),
        field,
        "the field stays put"
    );
    assert!(bar.top() > field.bottom());
    assert!(browser.drawn(cx, button(0)).top() >= bar.top());
    assert!(browser.bounds(cx, "sidebar-field-extensions").is_none());
    assert!(browser.drawn(cx, "sidebar-list").top() > list.top());
    browser.host.set_extensions(Vec::new());
    browser.redraw(cx);
    assert!(browser.bounds(cx, "sidebar-extensions").is_none());
    assert_eq!(browser.drawn(cx, "sidebar-list").top(), list.top());
}

#[gpui::test]
fn the_row_wraps_then_overflows_without_leaving_the_sidebar(cx: &mut TestAppContext) {
    let browser = open_with(cx, 1, true);
    for width in [188, 230, 320, 400] {
        setting(&browser, cx, "sidebarWidth", width);
        for count in [1, 3, 5, 7, 12, 30] {
            browser
                .host
                .set_extensions((0..count).map(pinned).collect());
            browser.redraw(cx);
            let case = format!("{count} at {width}");
            let bar = browser.drawn(cx, "sidebar-extensions");
            let field = browser.drawn(cx, "arc-address");
            assert_eq!(
                (bar.left(), bar.right()),
                (field.left(), field.right()),
                "{case}"
            );
            assert!(
                browser.drawn(cx, "new-tab-row").top() >= bar.bottom(),
                "{case}"
            );
            let mut shown = 0;
            for index in 0..count {
                let Some(cell) = browser.bounds(cx, button(index)) else {
                    break;
                };
                assert!(cell.left() >= bar.left() - px(0.5), "{case}");
                assert!(cell.right() <= bar.right() + px(0.5), "{case}");
                assert!(cell.bottom() <= bar.bottom() + px(0.5), "{case}");
                shown += 1;
            }
            let more = browser.bounds(cx, "toolbar-extensions");
            assert_eq!(more.is_some(), shown < count, "{case}");
            if let Some(more) = more {
                assert!(more.right() <= bar.right() + px(0.5), "{case}");
                assert!(more.bottom() <= bar.bottom() + px(0.5), "{case}");
            }
        }
    }
    browser.click(cx, "toolbar-extensions");
    assert!(browser.bounds(cx, "menu-extension:ext29").is_some());
}

#[gpui::test]
fn a_button_runs_its_action_and_its_popup_hangs_from_it(cx: &mut TestAppContext) {
    let browser = open_with(cx, 4, true);
    let tab = browser.active();
    browser.click(cx, button(2));
    assert!(browser.host.calls().contains(&HostCall::Extension {
        tab,
        extension: "ext2".into(),
    }));
    let anchor = crate::popovers::extensions::anchor_of(&browser.window, "ext2").expect("measured");
    let cell = browser.drawn(cx, button(2));
    assert_eq!(anchor.center(), cell.center());
    assert!(cell.size.width - anchor.size.width <= px(1.));
}

#[gpui::test]
fn right_click_opens_the_extensions_own_menu(cx: &mut TestAppContext) {
    let browser = open_with(cx, 2, true);
    let at = browser.drawn(cx, button(1)).center();
    let mut visual = browser.visual(cx);
    visual.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    visual.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    visual.run_until_parked();
    browser.redraw(cx);
    assert!(browser.bounds(cx, "menu-manage").is_some());
    browser.click(cx, "menu-pin");
    assert!(browser.host.calls().contains(&HostCall::PinExtension {
        window: browser.window.clone(),
        extension: "ext1".into(),
        pinned: false,
    }));
}

#[gpui::test]
fn dragging_a_button_onto_the_second_row_moves_it_there(cx: &mut TestAppContext) {
    let browser = open_with(cx, 10, true);
    let from = browser.drawn(cx, button(0)).center();
    let to = browser.drawn(cx, button(7)).center();
    assert!(to.y > from.y, "the row wrapped");
    let mut visual = browser.visual(cx);
    visual.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    for at in [
        from + point(px(6.), px(0.)),
        from + point(px(7.), px(0.)),
        to,
        to + point(px(6.), px(0.)),
    ] {
        visual.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::none());
        visual.run_until_parked();
    }
    visual.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    visual.run_until_parked();
    let moves: Vec<_> = browser
        .host
        .calls()
        .into_iter()
        .filter(|call| matches!(call, HostCall::MoveExtension { .. }))
        .collect();
    assert!(
        matches!(moves.as_slice(), [HostCall::MoveExtension { extension, to: 7, .. }] if extension == "ext0"),
        "{moves:?}"
    );
}

#[gpui::test]
fn the_row_leaves_with_the_field_in_other_layouts(cx: &mut TestAppContext) {
    let browser = open_with(cx, 2, true);
    assert!(browser.bounds(cx, "sidebar-extensions").is_some());
    setting(&browser, cx, "addressBar", "toolbar");
    assert!(browser.bounds(cx, "sidebar-extensions").is_none());
    assert!(browser.bounds(cx, button(0)).is_some());
    setting(&browser, cx, "addressBar", "sidebar");
    setting(&browser, cx, "minimalismMode", true);
    assert!(browser.bounds(cx, "sidebar-extensions").is_none());
}
