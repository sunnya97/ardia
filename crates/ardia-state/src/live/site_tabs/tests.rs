use super::*;
use crate::ids::{IdGen, ProfileId};
use crate::model::TabPin;
use crate::state::BrowserState;
use crate::{Action, NewTab, PageUpdate};

struct World {
    s: BrowserState,
    ids: IdGen,
}

impl World {
    fn new() -> World {
        let (s, _) = BrowserState::hydrate(
            crate::persistence::session::SessionData::fresh(Default::default()),
            0,
        );
        World {
            s,
            ids: IdGen::new(0),
        }
    }

    fn act(&mut self, action: Action) -> crate::Outcome {
        self.s.apply(action, 1, &self.ids).expect("action applies")
    }

    fn window(&mut self, kind: WindowKind, profile: Option<ProfileId>) -> WindowId {
        self.act(Action::OpenWindow {
            kind,
            profile,
            url: None,
            frame: None,
        })
        .window
        .expect("a window")
    }

    fn tab(&mut self, window: &WindowId, url: &str) -> TabId {
        self.act(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: Some(url.into()),
                background: true,
                ..NewTab::default()
            },
        })
        .tab
        .expect("a tab")
    }

    fn page(&mut self, tab: &TabId, url: Option<&str>, title: Option<&str>) {
        self.act(Action::UpdatePage {
            tab: tab.clone(),
            update: PageUpdate {
                url: url.map(str::to_owned),
                title: title.map(str::to_owned),
                ..PageUpdate::default()
            },
        });
    }

    fn listed(&self, profile: &str) -> Vec<TabId> {
        site_tabs(&self.s, profile, "example.com")
            .into_iter()
            .map(|x| x.tab)
            .collect()
    }

    fn profile_of(&self, window: &WindowId) -> String {
        self.s.windows[window].profile_id.as_str().to_owned()
    }
}

#[test]
fn a_site_canonicalizes_like_the_shared_host_vectors() {
    let vectors: Vec<(String, Option<String>)> = serde_json::from_str(include_str!(
        "../../../../../tests/fixtures/site-tab-hosts.json"
    ))
    .expect("the shared site host vectors");
    assert!(!vectors.is_empty());
    for (input, site) in vectors {
        assert_eq!(canonical_site(&input), site, "{input:?}");
    }
}

#[test]
fn a_site_canonicalizes_to_its_host_alone() {
    let longest = format!("{}.example", vec!["a".repeat(63); 3].join("."));
    for (input, site) in [
        ("HTTP://news.example.com:80", "news.example.com"),
        ("https://BÜCHER.example/x", "xn--bcher-kva.example"),
        ("xn--bcher-kva.example", "xn--bcher-kva.example"),
        ("localhost", "localhost"),
        ("http://localhost:3000/app", "localhost"),
        ("[::1]", "[::1]"),
        ("http://[2001:DB8::1]:8080/x", "[2001:db8::1]"),
        ("example.com/\\path", "example.com"),
        (
            "example.org/redirect?next=https://elsewhere.example",
            "example.org",
        ),
        ("example.org/a://b", "example.org"),
        ("Https://example.org", "example.org"),
        ("a-b.example.com", "a-b.example.com"),
        (longest.as_str(), longest.as_str()),
    ] {
        assert_eq!(canonical_site(input).as_deref(), Some(site), "{input:?}");
    }
    let too_long_host = format!("{}.example", vec!["a".repeat(63); 4].join("."));
    let too_long_label = format!("{}.example", "a".repeat(64));
    let too_long_input = format!("example.com/{}", "a".repeat(MAX_SITE_INPUT));
    for input in [
        "",
        "   ",
        "ftp://example.com",
        "javascript:alert(1)",
        "data:text/html,hi",
        "mailto:me@example.com",
        "chrome://settings",
        "1http://example.org",
        "ardia://example.com",
        "https://",
        "user@example.com",
        "https://example.com@evil.example/",
        ".example.com",
        "example.com..",
        "example.com:",
        "example.com:port",
        "http:/example.com",
        "-example.com",
        "example-.com",
        "under_score.example.com",
        "::1",
        "[::1",
        "https://[::1/",
        "?q=1",
        too_long_host.as_str(),
        too_long_label.as_str(),
        too_long_input.as_str(),
    ] {
        assert_eq!(canonical_site(input), None, "{input:?}");
    }
}

#[test]
fn a_tab_is_on_a_site_at_its_host_or_a_true_subdomain() {
    let on = |url: &str, site: &str| on_site(url, site);
    for (url, site) in [
        ("https://example.com", "example.com"),
        ("http://example.com/a?b", "example.com"),
        ("https://www.example.com/", "example.com"),
        ("https://a.b.example.com/", "example.com"),
        ("https://EXAMPLE.com./x", "example.com"),
        ("https://user@example.com:8443/", "example.com"),
        ("  https://example.com/  ", "example.com"),
        ("https://www.example.com/", "www.example.com"),
        ("https://m.www.example.com/", "www.example.com"),
        ("https://bücher.example/", "xn--bcher-kva.example"),
        ("http://localhost:3000/", "localhost"),
        ("http://127.0.0.1:9/", "127.0.0.1"),
        ("http://[::1]:8080/", "[::1]"),
        ("https://x.com/home", "x.com"),
    ] {
        assert!(on(url, site), "{url} is on {site}");
    }
    for (url, site) in [
        ("https://example.com/", ""),
        ("example.com", "example.com"),
        ("https://notexample.com/", "example.com"),
        ("https://example.com.evil.example/", "example.com"),
        ("https://evil.example/example.com", "example.com"),
        ("https://evil.example/?u=https://example.com", "example.com"),
        ("https://example.com@evil.example/", "example.com"),
        ("https://evil-example.com/", "example.com"),
        ("https://example.com/", "www.example.com"),
        ("https://wwwexample.com/", "example.com"),
        ("ftp://example.com/", "example.com"),
        ("file:///example.com", "example.com"),
        ("javascript:alert('example.com')", "example.com"),
        ("data:text/html,example.com", "example.com"),
        ("about:blank", "example.com"),
        ("https://a..example.com/", "example.com"),
        ("https://twitter.com/someone", "x.com"),
        ("http://127.0.0.2/", "127.0.0.1"),
        ("http://1.127.0.0.1/", "127.0.0.1"),
        ("http://[::2]/", "[::1]"),
        ("https://sub.localhost/", "[::1]"),
    ] {
        assert!(!on(url, site), "{url:?} isn't on {site:?}");
    }
}

#[test]
fn tabs_list_per_instance_across_regular_windows_of_one_profile() {
    let mut w = World::new();
    let first = w.window(WindowKind::Main, None);
    let profile = w.profile_of(&first);
    let home = w.tab(&first, "https://example.com/home");
    let same = w.tab(&first, "https://example.com/home");
    let elsewhere = w.tab(&first, "https://example.org/");
    let second = w.window(WindowKind::Main, None);
    let bird = w.tab(&second, "https://news.example.com/someone");
    let mobile = w.tab(&second, "https://m.news.example.com/a");
    let lookalike = w.tab(&second, "https://example.com.evil.example/home");
    let private = w.window(WindowKind::Incognito, None);
    let secret = w.tab(&private, "https://example.com/secret");
    let little = w.window(WindowKind::LittleArdia, None);
    let small = w.tab(&little, "https://example.com/little");
    let work = w
        .act(Action::CreateProfile {
            name: "Work".into(),
            color: None,
            icon: None,
        })
        .profile
        .expect("a profile");
    let work_window = w.window(WindowKind::Main, Some(work.clone()));
    let work_tab = w.tab(&work_window, "https://example.com/work");

    let listed = w.listed(&profile);
    assert_eq!(listed, vec![home.clone(), same.clone(), bird, mobile]);
    assert_ne!(home, same, "two tabs on one URL stay two rows");
    for gone in [&elsewhere, &lookalike, &secret, &small, &work_tab] {
        assert!(!listed.contains(gone), "{gone} isn't listed");
    }
    assert_eq!(w.listed(work.as_str()), vec![work_tab.clone()]);
    let private_profile = w.s.windows[&private].profile_id.as_str().to_owned();
    assert!(
        w.listed(&private_profile).is_empty(),
        "never lists private tabs"
    );
    assert!(find(&w.s, &profile, "example.com", secret.as_str()).is_none());
    assert!(find(&w.s, &profile, "example.com", work_tab.as_str()).is_none());
    assert!(find(&w.s, &profile, "example.com", "no-such-tab").is_none());
    assert_eq!(
        find(&w.s, &profile, "example.com", same.as_str()),
        Some(SiteTab {
            tab: same,
            window: first
        })
    );
    assert!(w.listed("no-such-profile").is_empty());
}

#[test]
fn navigating_retitling_and_closing_change_the_rows_at_once() {
    let mut w = World::new();
    let window = w.window(WindowKind::Main, None);
    let profile = w.profile_of(&window);
    let a = w.tab(&window, "https://example.org/");
    let b = w.tab(&window, "https://example.com/home");
    assert_eq!(w.listed(&profile), vec![b.clone()]);
    w.page(&a, Some("https://example.com/explore"), None);
    assert_eq!(w.listed(&profile), vec![a.clone(), b.clone()]);
    w.page(&b, None, Some("Home / X"));
    assert_eq!(w.listed(&profile), vec![a.clone(), b.clone()]);
    w.page(&b, Some("https://example.org/left"), None);
    assert_eq!(w.listed(&profile), vec![a.clone()]);
    w.page(&a, Some("not a url"), None);
    assert!(w.listed(&profile).is_empty());
    w.page(&a, Some("https://news.example.com/back"), None);
    assert_eq!(w.listed(&profile), vec![a.clone()]);
    w.act(Action::CloseTabs {
        tabs: vec![a.clone()],
        last_closes_window: false,
    });
    assert!(w.listed(&profile).is_empty());
    assert!(find(&w.s, &profile, "example.com", a.as_str()).is_none());
}

#[test]
fn a_moved_tab_follows_its_new_window() {
    let mut w = World::new();
    let first = w.window(WindowKind::Main, None);
    let profile = w.profile_of(&first);
    let tab = w.tab(&first, "https://example.com/home");
    let second = w.window(WindowKind::Main, None);
    w.act(Action::MoveTab {
        tab: tab.clone(),
        window: second.clone(),
        index: 0,
    });
    assert_eq!(
        site_tabs(&w.s, &profile, "example.com"),
        vec![SiteTab {
            tab,
            window: second
        }]
    );
}

#[test]
fn a_pinned_site_tab_mirrored_into_each_window_lists_once() {
    let mut w = World::new();
    let first = w.window(WindowKind::Main, None);
    let profile = w.profile_of(&first);
    let pinned = w
        .act(Action::NewTab {
            window: first,
            tab: NewTab {
                url: Some("https://example.com/home".into()),
                pin: Some(TabPin::TILE),
                background: true,
                ..NewTab::default()
            },
        })
        .tab
        .expect("a pinned tab");
    let second = w.window(WindowKind::Main, None);
    let copies: Vec<TabId> = w.s.windows[&second]
        .tab_ids
        .iter()
        .filter(|t| w.s.tabs[*t].pin.is_some())
        .cloned()
        .collect();
    assert_eq!(copies.len(), 1, "the second window has a copy of the pin");
    let listed = w.listed(&profile);
    assert_eq!(listed.len(), 1, "one row for one pinned tab: {listed:?}");
    assert!(listed[0] == pinned || listed[0] == copies[0]);
}

#[test]
fn a_folder_lists_only_its_own_site_and_nothing_without_one() {
    let mut w = World::new();
    let window = w.window(WindowKind::Main, None);
    let profile = w.profile_of(&window);
    let docs = w.tab(&window, "https://docs.example.com/a");
    let other = w.tab(&window, "https://example.org/");
    let mut live = crate::live::LiveState::default();
    let id = live
        .create_site_folder("ls".into(), &profile, "HTTPS://Example.com:8443/x", 0)
        .expect("a folder");
    let folder = live.folders[&id].clone();
    assert_eq!(folder.kind, LiveFolderKind::SiteTabs);
    assert_eq!(folder.site.as_deref(), Some("example.com"));
    assert_eq!(folder.name, "example.com");
    assert!(folder.sources.is_empty());
    let listed: Vec<TabId> = folder_tabs(&w.s, &folder)
        .into_iter()
        .map(|t| t.tab)
        .collect();
    assert_eq!(listed, vec![docs.clone()]);
    assert!(find_in(&w.s, &folder, docs.as_str()).is_some());
    assert!(find_in(&w.s, &folder, other.as_str()).is_none());
    assert!(
        live.create_site_folder("bad".into(), &profile, "mailto:a@b.c", 0)
            .is_none()
    );
    assert!(!live.folders.contains_key("bad"));
    let mut siteless = folder.clone();
    siteless.site = None;
    assert!(folder_tabs(&w.s, &siteless).is_empty());
    assert!(find_in(&w.s, &siteless, docs.as_str()).is_none());
    let mut documents = folder;
    documents.kind = LiveFolderKind::Documents;
    assert!(folder_tabs(&w.s, &documents).is_empty());
    live.update_folder(&id, |f| {
        f.site = Some("example.org".into());
        f.name = "Mine".into();
    });
    assert_eq!(live.folders[&id].site.as_deref(), Some("example.com"));
    assert_eq!(live.folders[&id].name, "Mine");
    assert_eq!(
        crate::live::folder_icon(&live.folders[&id]).0,
        "https://example.com"
    );
    assert_eq!(
        live.status_text(&id, 0, None),
        "Follows your open example.com tabs"
    );
}

#[test]
fn a_saved_site_reads_back_canonical_and_a_wrong_one_lists_nothing() {
    let saved = serde_json::json!({"version": 2, "folders": {
        "a": {"id": "a", "profileId": "p", "kind": "siteTabs", "name": "A", "site": "Example.COM.", "sources": ["github"]},
        "b": {"id": "b", "profileId": "p", "kind": "siteTabs", "name": "B", "site": "javascript:alert(1)"},
        "c": {"id": "c", "profileId": "p", "kind": "siteTabs", "name": "C", "site": 42},
        "d": {"id": "d", "profileId": "p", "kind": "siteTabs", "name": "D"},
        "e": {"id": "e", "profileId": "p", "kind": "documents", "name": "E", "site": "example.com", "sources": ["notion"]}
    }, "folderOrder": ["a", "b", "c", "d", "e"]});
    let live = crate::live::LiveState::from_saved(saved, 0);
    assert_eq!(live.folder_order, ["a", "b", "c", "d", "e"]);
    assert_eq!(live.folders["a"].site.as_deref(), Some("example.com"));
    assert!(live.folders["a"].sources.is_empty());
    for id in ["b", "c", "d", "e"] {
        assert_eq!(live.folders[id].site, None, "{id}");
    }
    assert_eq!(live.status_text("b", 0, None), STATUS);
    let written = live.saved();
    assert_eq!(written["folders"]["a"]["site"], "example.com");
    assert_eq!(written["folders"]["a"]["kind"], "siteTabs");
    for id in ["b", "c", "d", "e"] {
        assert!(written["folders"][id].get("site").is_none(), "{id}");
    }
}

#[test]
fn a_page_url_gives_its_site_host_without_the_input_limit() {
    let long = format!(
        "https://Docs.Example.org./{}",
        "a".repeat(MAX_SITE_INPUT * 2)
    );
    assert_eq!(site_of_url(&long).as_deref(), Some("docs.example.org"));
    for (url, site) in [
        ("http://localhost:3000/app", "localhost"),
        ("https://[2001:db8::1]:9090/", "[2001:db8::1]"),
        ("https://user:pw@example.org/", "example.org"),
        ("https://bücher.example/", "xn--bcher-kva.example"),
    ] {
        assert_eq!(site_of_url(url).as_deref(), Some(site), "{url}");
    }
    for url in [
        "",
        "about:blank",
        "chrome://settings",
        "ardia://newtab",
        "file:///tmp/a.html",
        "data:text/html,hi",
        "javascript:alert(1)",
        "example.org",
        "https://under_score.example/",
        "https://a..example/",
    ] {
        assert_eq!(site_of_url(url), None, "{url:?}");
    }
}

fn sharing_work_profile(w: &mut World) -> ProfileId {
    let work = ProfileId::new("work");
    let mut profile =
        crate::profiles::Profile::new(work.clone(), "Work", ardia_theme::ProfileColor::Plum, 0);
    profile.share_top_apps = true;
    profile.data_id = Some(ProfileId::default_profile().to_string());
    std::sync::Arc::make_mut(&mut w.s.profiles).insert(work.clone(), std::sync::Arc::new(profile));
    std::sync::Arc::make_mut(&mut w.s.profile_order).push(work.clone());
    w.act(Action::UpdateProfile {
        profile: ProfileId::default_profile(),
        patch: crate::actions::ProfilePatch {
            share_top_apps: Some(true),
            ..Default::default()
        },
    });
    work
}

#[test]
fn a_frozen_top_app_copy_shows_the_page_its_holder_hands_over() {
    let mut w = World::new();
    let home = w.window(WindowKind::Main, None);
    let work_window = w.window(WindowKind::Main, None);
    let work = sharing_work_profile(&mut w);
    w.act(Action::SwitchProfile {
        window: work_window.clone(),
        profile: work.clone(),
    });
    let holder = w
        .act(Action::NewTab {
            window: home.clone(),
            tab: NewTab {
                url: Some("https://example.com/app".into()),
                pin: Some(TabPin::TILE),
                ..NewTab::default()
            },
        })
        .tab
        .expect("a top app");
    w.act(Action::ActivateTab {
        tab: holder.clone(),
    });
    assert!(w.s.tabs[&holder].page.has_page(), "the holder has the page");
    let listed = site_tabs(&w.s, work.as_str(), "example.com");
    let [copy] = listed.as_slice() else {
        panic!("the work profile lists its one copy: {listed:?}");
    };
    assert_ne!(copy.tab, holder);
    assert_eq!(copy.window, work_window);
    assert!(!w.s.tabs[&copy.tab].page.has_page(), "the copy is frozen");

    let shown = shown_on_activation(&w.s, copy);
    assert_eq!(
        shown,
        SiteTab {
            tab: holder,
            window: work_window.clone()
        }
    );
    w.act(Action::ActivateTab {
        tab: copy.tab.clone(),
    });
    assert_eq!(
        w.s.windows[&work_window].active_tab(),
        Some(&shown.tab),
        "the window shows the tab the prediction named"
    );
    assert_eq!(w.s.tabs[&shown.tab].window_id, shown.window);
    assert_eq!(
        w.s.tabs[&copy.tab].window_id, home,
        "the copy took the holder's place"
    );

    let plain = w.tab(&home, "https://example.com/plain");
    let found = find(
        &w.s,
        ProfileId::default_profile().as_str(),
        "example.com",
        plain.as_str(),
    )
    .expect("a plain tab");
    assert_eq!(shown_on_activation(&w.s, &found), found);
}
