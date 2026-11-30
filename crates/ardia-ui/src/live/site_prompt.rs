use std::sync::Arc;

use ardia_state::live::{LiveCommand, site_tabs};
use ardia_state::windows::WindowKind;
use ardia_state::{BrowserState, WindowId};
use gpui::{App, Window};

use crate::host::{TextPrompt, UiHost};
use crate::msg::{Emit, Msg};

pub const TITLE: &str = "New Site Tabs Folder";
pub const HINT: &str = "Your open tabs on this site and its subdomains show up in the folder.";
pub const INVALID: &str = "Enter a website, like example.com or https://example.com.";

pub fn active_site(state: &BrowserState, window: &WindowId) -> Option<String> {
    site_tabs::canonical_site(&state.active_tab(window.as_str())?.url)
}

pub fn site_prompt(
    state: &BrowserState,
    window: &WindowId,
    rejected: Option<String>,
) -> Option<TextPrompt> {
    let w = state.window(window.as_str())?;
    if w.kind != WindowKind::Main || w.profile_id.is_incognito() {
        return None;
    }
    let (message, value) = match rejected {
        Some(typed) => (INVALID, typed),
        None => (HINT, active_site(state, window).unwrap_or_default()),
    };
    Some(TextPrompt {
        title: TITLE.into(),
        message: message.into(),
        value,
        placeholder: "example.com".into(),
        confirm: "Create".into(),
    })
}

pub fn answer(window: &WindowId, typed: String) -> Msg {
    match site_tabs::canonical_site(&typed) {
        Some(site) => Msg::Live(LiveCommand::CreateSiteFolder {
            window: window.clone(),
            site,
            name: None,
        }),
        None => Msg::NewSiteTabsFolder(Some(typed)),
    }
}

pub fn ask_site(
    host: &Arc<dyn UiHost>,
    emit: &Emit,
    window_id: &WindowId,
    state: &BrowserState,
    rejected: Option<String>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(prompt) = site_prompt(state, window_id, rejected) else {
        return;
    };
    let target = window_id.clone();
    crate::popovers::pin_prompts::ask(
        host,
        emit,
        window_id,
        prompt,
        move |typed| Some(answer(&target, typed)),
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_site_becomes_its_canonical_host_and_anything_else_asks_again() {
        let window = WindowId::new("w");
        for typed in [
            "Example.COM",
            " https://docs.example.com/a?b ",
            "example.com.",
        ] {
            let site = site_tabs::canonical_site(typed).expect("a site");
            assert_eq!(
                answer(&window, typed.to_owned()),
                Msg::Live(LiveCommand::CreateSiteFolder {
                    window: window.clone(),
                    site,
                    name: None,
                }),
                "{typed}"
            );
        }
        for typed in [
            "",
            "   ",
            "not a site",
            "ftp://example.com",
            "javascript:alert(1)",
        ] {
            assert_eq!(
                answer(&window, typed.to_owned()),
                Msg::NewSiteTabsFolder(Some(typed.to_owned())),
                "{typed:?}"
            );
        }
    }
}
