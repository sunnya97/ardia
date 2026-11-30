use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::net::Ipv4Addr;
use std::sync::Arc;

use url::{Host, Url};

use super::{LiveFolder, LiveFolderKind};
use crate::ids::{ProfileId, TabId, WindowId};
use crate::state::BrowserState;
use crate::tabs::Tab;
use crate::windows::{BrowserWindow, WindowKind};
use crate::{pin_share, tab_share};

pub const STATUS: &str = "Follows your open tabs on one site";
pub const SITES: &str = "Open tabs on one site";
pub const MAX_SITE_INPUT: usize = 2048;
pub const MAX_HOST: usize = 253;

pub fn status(site: Option<&str>) -> String {
    site.map_or_else(
        || STATUS.to_owned(),
        |s| format!("Follows your open {s} tabs"),
    )
}

pub fn empty(site: Option<&str>) -> String {
    format!(
        "Tabs you open on {} show up here",
        site.unwrap_or("this site")
    )
}

pub fn site_url(site: &str) -> String {
    format!("https://{site}")
}

fn host_of(url: &Url) -> Option<String> {
    match url.host()? {
        Host::Domain(domain) => {
            let domain = domain
                .strip_suffix('.')
                .unwrap_or(domain)
                .to_ascii_lowercase();
            (!domain.is_empty()
                && domain.len() <= MAX_HOST
                && domain.split('.').all(conventional_label))
            .then_some(domain)
        }
        Host::Ipv4(ip) => Some(ip.to_string()),
        Host::Ipv6(ip) => Some(format!("[{ip}]")),
    }
}

fn conventional_label(label: &str) -> bool {
    (1..=63).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn port_is_digits(authority: &str) -> bool {
    let after_host = match authority.strip_prefix('[') {
        Some(bracketed) => match bracketed.split_once(']') {
            Some((_, rest)) => rest,
            None => return false,
        },
        None => authority,
    };
    match after_host.split_once(':') {
        None => true,
        Some((_, port)) => !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()),
    }
}

fn is_scheme(text: &str) -> bool {
    let mut bytes = text.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

pub fn canonical_site(input: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty()
        || input.encode_utf16().count() > MAX_SITE_INPUT
        || input.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let rest = match input
        .split_once("://")
        .filter(|(scheme, _)| is_scheme(scheme))
    {
        Some((scheme, rest)) => {
            if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
                return None;
            }
            rest
        }
        None => input,
    };
    let authority = rest.split(['/', '?', '#', '\\']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') || !port_is_digits(authority) {
        return None;
    }
    host_of(&Url::parse(&format!("http://{rest}")).ok()?)
}

fn is_ip(site: &str) -> bool {
    site.starts_with('[') || site.parse::<Ipv4Addr>().is_ok()
}

pub fn site_of_url(url: &str) -> Option<String> {
    let parsed = Url::parse(url.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    host_of(&parsed)
}

pub fn on_site(url: &str, site: &str) -> bool {
    if site.is_empty() {
        return false;
    }
    let Some(host) = site_of_url(url) else {
        return false;
    };
    if host == site {
        return true;
    }
    !is_ip(site)
        && !is_ip(&host)
        && host
            .strip_suffix(site)
            .and_then(|rest| rest.strip_suffix('.'))
            .is_some_and(|sub| !sub.is_empty())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteTab {
    pub tab: TabId,
    pub window: WindowId,
}

fn regular<'a>(state: &'a BrowserState, window: &WindowId) -> Option<&'a BrowserWindow> {
    state
        .windows
        .get(window)
        .map(AsRef::as_ref)
        .filter(|w: &&BrowserWindow| w.kind == WindowKind::Main && !w.profile_id.is_incognito())
}

fn member(profile: &str, site: &str, tab: &Tab) -> bool {
    tab.profile_id.as_str() == profile
        && !tab.profile_id.is_incognito()
        && !tab.live.peek
        && on_site(&tab.url, site)
}

pub fn listed(state: &BrowserState, profile: &str, site: &str, tab: &Tab) -> bool {
    member(profile, site, tab)
        && regular(state, &tab.window_id).is_some_and(|w| w.tab_ids.contains(&tab.id))
}

fn preferred(a: &Tab, b: &Tab) -> bool {
    if a.page.has_page() != b.page.has_page() {
        a.page.has_page()
    } else {
        a.last_active_at > b.last_active_at
    }
}

pub fn site_tabs(state: &BrowserState, profile: &str, site: &str) -> Vec<SiteTab> {
    if site.is_empty() || profile.is_empty() || ProfileId::new(profile).is_incognito() {
        return Vec::new();
    }
    let mut found: Vec<&Arc<Tab>> = Vec::new();
    let mut families: HashMap<String, usize> = HashMap::new();
    for window in state.window_order.iter() {
        let Some(w) = regular(state, window) else {
            continue;
        };
        for tab in w.tab_ids.iter().filter_map(|id| state.tabs.get(id)) {
            if tab.window_id != w.id || !member(profile, site, tab) {
                continue;
            }
            if !pin_share::shares(state, Some(tab)) {
                found.push(tab);
                continue;
            }
            match families.entry(tab_share::family_key(tab)) {
                Entry::Vacant(slot) => {
                    slot.insert(found.len());
                    found.push(tab);
                }
                Entry::Occupied(slot) => {
                    let at = *slot.get();
                    if preferred(tab, found[at]) {
                        found[at] = tab;
                    }
                }
            }
        }
    }
    found
        .into_iter()
        .map(|t| SiteTab {
            tab: t.id.clone(),
            window: t.window_id.clone(),
        })
        .collect()
}

pub fn shown_on_activation(state: &BrowserState, found: &SiteTab) -> SiteTab {
    let hands_off = state
        .tabs
        .get(&found.tab)
        .is_some_and(|t| !t.page.has_page());
    let holder = hands_off
        .then(|| pin_share::holder_of(state, &found.tab))
        .flatten();
    SiteTab {
        tab: holder.map_or_else(|| found.tab.clone(), |h| h.id.clone()),
        window: found.window.clone(),
    }
}

pub fn find(state: &BrowserState, profile: &str, site: &str, tab: &str) -> Option<SiteTab> {
    site_tabs(state, profile, site)
        .into_iter()
        .find(|x| x.tab.as_str() == tab)
}

fn folder_site(folder: &LiveFolder) -> Option<&str> {
    (folder.kind == LiveFolderKind::SiteTabs)
        .then_some(folder.site.as_deref())
        .flatten()
}

pub fn folder_tabs(state: &BrowserState, folder: &LiveFolder) -> Vec<SiteTab> {
    folder_site(folder).map_or_else(Vec::new, |site| site_tabs(state, &folder.profile_id, site))
}

pub fn find_in(state: &BrowserState, folder: &LiveFolder, tab: &str) -> Option<SiteTab> {
    find(state, &folder.profile_id, folder_site(folder)?, tab)
}

#[cfg(test)]
mod tests;
