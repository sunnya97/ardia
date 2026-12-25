use ardia_state::ProfileId;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div};

use crate::scale::px;
use crate::settings::SettingsWindowView;

pub(crate) fn site_icon(
    view: &SettingsWindowView,
    profile: &ProfileId,
    url: &str,
    side: f32,
) -> AnyElement {
    let p = view.look.p;
    let favicon = match view.host.page_favicon(profile, url) {
        Some(image) => crate::primitives::favicon::Favicon::Image(image),
        None => crate::primitives::favicon::favicon_of(url, None, None, ""),
    };
    div()
        .flex_none()
        .size(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .child(crate::primitives::favicon::render_favicon(
            &favicon, side, &p,
        ))
        .into_any_element()
}
