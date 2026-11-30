use std::sync::Arc;

use ardia_state::live::{LiveCommand, LiveFolderKind, LiveSourceId};
use ardia_state::windows::WindowKind;
use ardia_state::{Action, BrowserStore, NewTab};
use serde_json::{Value, json};

use super::*;
use crate::net::stub::{StubTransport, json as reply};

fn github_stub() -> Arc<StubTransport> {
    let pr = json!({"id": "PR_1", "state": "OPEN", "number": 1, "title": "One", "url": "https://github.com/a/b/pull/1", "isDraft": false, "updatedAt": "2026-01-01T00:00:00Z", "headRefName": "h", "baseRefName": "main", "mergeable": "MERGEABLE", "repository": {"nameWithOwner": "a/b"}, "author": {"login": "me"}, "comments": {"totalCount": 0}, "commits": {"nodes": []}});
    StubTransport::new(Box::new(move |_, _, body| {
        let body: Value = serde_json::from_slice(body.unwrap_or_default()).unwrap_or_default();
        let query = body["query"].as_str().unwrap_or_default();
        if query.contains("viewer") {
            reply(
                200,
                json!({"data": {"viewer": {"login": "octo", "name": "Octo", "avatarUrl": "a"}}}),
            )
        } else if query.contains("LiveFolderSearch") {
            let q = body["variables"]["q"].as_str().unwrap_or_default();
            let nodes = if q.contains("author:@me") {
                json!([{"id": "PR_1", "updatedAt": "t"}])
            } else {
                json!([])
            };
            reply(200, json!({"data": {"search": {"nodes": nodes}}}))
        } else if query.contains("LiveFolderDirect") {
            reply(200, json!({"data": {"search": {"nodes": []}}}))
        } else {
            reply(200, json!({"data": {"nodes": [pr.clone()]}}))
        }
    }))
}

fn hub_with(
    dir: &std::path::Path,
    transport: Arc<StubTransport>,
    store: Option<Arc<BrowserStore>>,
) -> Arc<LiveHub> {
    LiveHub::new(
        Some(dir.to_path_buf()),
        SecretStore::isolated(dir.to_path_buf()),
        Some(transport as Arc<dyn Transport>),
        Endpoints {
            mock: Some("http://stub".into()),
        },
        store,
    )
}

#[test]
fn connect_create_refresh_and_open_an_item() {
    let dir = tempfile::tempdir().expect("dir");
    let store = Arc::new(BrowserStore::in_memory(
        ardia_state::BrowserState::from_session(
            ardia_state::persistence::session::SessionData::fresh(
                ardia_state::persistence::session::LoadOptions::default(),
            ),
            1_795_000_000_000,
        ),
        ardia_state::ids::IdGen::with_launch("live"),
    ));
    let window = store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: None,
            url: None,
            frame: None,
        })
        .ok()
        .and_then(|o| o.window);
    let Some(window) = window else {
        return;
    };
    let hub = hub_with(dir.path(), github_stub(), Some(Arc::clone(&store)));
    hub.connect(LiveSourceId::Github, " tok ", None, None)
        .expect("connected");
    assert_eq!(hub.snapshot().accounts[&LiveSourceId::Github].login, "octo");
    hub.command(LiveCommand::CreateFolder {
        window: window.clone(),
        kind: LiveFolderKind::PullRequests,
        sources: None,
        name: None,
    });
    let folder = hub.snapshot().folder_order[0].clone();
    hub.refresh_folder(&folder, true);
    let live = hub.snapshot();
    assert_eq!(live.items[&folder].len(), 1);
    assert_eq!(hub.status_text(&folder), "Updated just now");
    hub.command(LiveCommand::OpenItem {
        window,
        folder: folder.clone(),
        item: "github:PR_1".into(),
        background: false,
    });
    let state = store.snapshot();
    let tab = state
        .tabs
        .values()
        .find(|t| t.live_item.is_some())
        .expect("a live tab");
    assert_eq!(
        tab.pinned_url.as_deref(),
        Some("https://github.com/a/b/pull/1")
    );
    hub.command(LiveCommand::RemoveFolder { folder });
    assert!(
        store
            .snapshot()
            .tabs
            .values()
            .all(|t| t.live_item.is_none())
    );
    let _ = NewTab::default();
}

#[test]
fn state_saves_to_the_canonical_document_and_loads_back() {
    let dir = tempfile::tempdir().expect("dir");
    std::fs::write(
        dir.path().join(CANONICAL_DOC),
        json!({"format": 1, "revision": 4, "epoch": "e", "payload": {"folders": {}, "folderOrder": [], "version": 1}}).to_string(),
    )
    .expect("write");
    let hub = hub_with(dir.path(), github_stub(), None);
    hub.update(false, |s| {
        s.create_folder("lf-x".into(), "default", LiveFolderKind::Documents, None, 1);
    });
    assert!(hub.save_now());
    let saved: Value =
        serde_json::from_slice(&std::fs::read(dir.path().join(CANONICAL_DOC)).expect("read"))
            .expect("json");
    assert_eq!(saved["revision"], 5);
    assert_eq!(saved["epoch"], "e");
    assert_eq!(saved["payload"]["folderOrder"][0], "lf-x");
    let again = hub_with(dir.path(), github_stub(), None);
    assert!(again.snapshot().folders.contains_key("lf-x"));
}

fn taken(field: &str) -> u64 {
    ardia_telemetry::counts::take(ardia_telemetry::consent_now().as_ref())
        .get(field)
        .and_then(Value::as_u64)
        .unwrap_or(0)
}

#[test]
fn a_save_with_nothing_new_is_counted_and_leaves_the_document_alone() {
    let _started = crate::telemetry::test_client::start(true);
    let dir = tempfile::tempdir().expect("dir");
    let hub = hub_with(dir.path(), github_stub(), None);
    hub.update(false, |s| {
        s.create_folder(
            "lf-same".into(),
            "default",
            LiveFolderKind::Documents,
            None,
            1,
        );
    });
    let _ = taken("live_saves_unchanged");
    assert!(hub.save_now());
    let read = || -> Value {
        serde_json::from_slice(&std::fs::read(dir.path().join(CANONICAL_DOC)).expect("read"))
            .expect("json")
    };
    let first = read()["revision"].clone();
    assert!(hub.save_now());
    assert_eq!(read()["revision"], first);
    assert_eq!(taken("live_saves_unchanged"), 1);
    hub.update(false, |s| {
        s.create_folder(
            "lf-more".into(),
            "default",
            LiveFolderKind::Documents,
            None,
            2,
        );
    });
    assert!(hub.save_now());
    assert_ne!(read()["revision"], first);
    assert_eq!(taken("live_saves_unchanged"), 0);
}

#[test]
fn each_source_a_folder_refresh_asks_is_counted_as_a_fetch() {
    let _started = crate::telemetry::test_client::start(true);
    let dir = tempfile::tempdir().expect("dir");
    let hub = hub_with(dir.path(), github_stub(), None);
    hub.update(false, |s| {
        s.create_folder(
            "lf-fetches".into(),
            "p",
            LiveFolderKind::Documents,
            Some(vec![LiveSourceId::Notion, LiveSourceId::Confluence]),
            0,
        );
    });
    let _ = taken("live_source_fetches");
    hub.refresh_folder("lf-fetches", false);
    assert_eq!(taken("live_source_fetches"), 2);
}

#[test]
fn refreshes_asked_while_a_source_fetch_runs_share_it() {
    let _started = crate::telemetry::test_client::start(true);
    let dir = tempfile::tempdir().expect("dir");
    let hub = hub_with(dir.path(), github_stub(), None);
    hub.connect(LiveSourceId::Github, "tok", None, None)
        .expect("connected");
    hub.update(false, |s| {
        for id in ["lf-a", "lf-b"] {
            s.create_folder(
                id.into(),
                "p",
                LiveFolderKind::PullRequests,
                Some(vec![LiveSourceId::Github]),
                0,
            );
        }
    });
    let fetches = || {
        let counts = ardia_telemetry::counts::take(ardia_telemetry::consent_now().as_ref());
        let field = |name: &str| counts.get(name).and_then(Value::as_u64).unwrap_or(0);
        (
            field("live_source_fetches"),
            field("live_source_fetches_shared"),
        )
    };
    let _ = fetches();
    hub.refresh_folders(vec!["lf-a".into(), "lf-b".into()], false);
    assert_eq!(fetches(), (1, 1), "folders refreshed together");
    for folder in ["lf-a", "lf-b"] {
        assert_eq!(hub.snapshot().items[folder].len(), 1, "{folder}");
    }
    hub.refresh_folder("lf-b", true);
    assert_eq!(fetches(), (1, 0), "a refresh asked after the fetch landed");
    let asked = hub.fetch_clock.load(Ordering::Acquire);
    hub.refresh_folder("lf-a", false);
    hub.refresh_folder_asked("lf-b", false, asked);
    assert_eq!(fetches(), (1, 1), "a refresh queued while the fetch ran");
    hub.update(false, |s| {
        s.update_folder("lf-b", |f| f.filters.authored = !f.filters.authored)
    });
    let asked = hub.fetch_clock.load(Ordering::Acquire);
    hub.refresh_folder("lf-a", false);
    hub.refresh_folder_asked("lf-b", false, asked);
    assert_eq!(fetches(), (2, 0), "other filters fetch on their own");
    hub.forget_shared_fetches();
    assert!(hub.shared_fetches.lock().is_empty());
}

#[test]
fn signed_out_sources_report_an_error_on_first_fetch() {
    let dir = tempfile::tempdir().expect("dir");
    let hub = hub_with(dir.path(), github_stub(), None);
    hub.update(false, |s| {
        s.create_folder(
            "lf".into(),
            "p",
            LiveFolderKind::Documents,
            Some(vec![LiveSourceId::Notion]),
            0,
        );
    });
    hub.refresh_folder("lf", false);
    assert_eq!(hub.status_text("lf"), "Connect Notion in Settings");
    assert_eq!(radix36(35), "z");
}

#[test]
fn a_scheduled_save_runs_under_the_consent_of_the_change_that_scheduled_it() {
    let started = crate::telemetry::test_client::start(false);
    let dir = tempfile::tempdir().expect("dir");
    let hub = hub_with(dir.path(), github_stub(), None);
    hub.update(true, |s| {
        s.create_folder(
            "lf-save".into(),
            "default",
            LiveFolderKind::Documents,
            None,
            1,
        );
    });
    started
        .client
        .set_sharing(true, ardia_telemetry::SharingSource::Settings, None);
    assert!(ardia_telemetry::consent_now().is_some());
    let (due, _) = hub.take_due(i64::MAX);
    let saves: Vec<_> = due
        .into_iter()
        .filter(|timer| *timer.get() == Timer::Save)
        .map(|timer| timer.run(|_| crate::counted::token()))
        .collect();
    assert_eq!(
        saves,
        vec![None],
        "the change was made while sharing was off"
    );
}

fn store_with_windows(count: usize) -> (Arc<BrowserStore>, Vec<ardia_state::WindowId>) {
    let store = Arc::new(BrowserStore::in_memory(
        ardia_state::BrowserState::from_session(
            ardia_state::persistence::session::SessionData::fresh(
                ardia_state::persistence::session::LoadOptions::default(),
            ),
            1_795_000_000_000,
        ),
        ardia_state::ids::IdGen::with_launch("sitetabs"),
    ));
    let windows = (0..count)
        .filter_map(|_| {
            store
                .dispatch(Action::OpenWindow {
                    kind: WindowKind::Main,
                    profile: None,
                    url: None,
                    frame: None,
                })
                .ok()
                .and_then(|o| o.window)
        })
        .collect();
    (store, windows)
}

fn open_tab(store: &BrowserStore, window: &ardia_state::WindowId, url: &str) -> ardia_state::TabId {
    store
        .dispatch(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: Some(url.into()),
                background: true,
                ..NewTab::default()
            },
        })
        .ok()
        .and_then(|o| o.tab)
        .expect("a tab")
}

fn silent_stub() -> Arc<StubTransport> {
    StubTransport::new(Box::new(|_, _, _| reply(500, json!({}))))
}

#[test]
fn a_site_tabs_folder_never_fetches_and_reveals_the_owning_window() {
    let _started = crate::telemetry::test_client::start(true);
    let dir = tempfile::tempdir().expect("dir");
    let (store, windows) = store_with_windows(2);
    let [first, second] = windows.as_slice() else {
        panic!("two windows");
    };
    let here = open_tab(&store, first, "https://example.com/home");
    let there = open_tab(&store, second, "https://news.example.com/someone");
    let twin = open_tab(&store, second, "https://news.example.com/someone");
    let elsewhere = open_tab(&store, second, "https://example.org/");
    let private = store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Incognito,
            profile: None,
            url: None,
            frame: None,
        })
        .ok()
        .and_then(|o| o.window)
        .expect("a private window");
    let secret = open_tab(&store, &private, "https://example.com/secret");
    let transport = silent_stub();
    let hub = hub_with(dir.path(), Arc::clone(&transport), Some(Arc::clone(&store)));
    let raised: Arc<Mutex<Vec<ardia_state::WindowId>>> = Arc::default();
    hub.set_window_raiser({
        let raised = Arc::clone(&raised);
        Arc::new(move |w| raised.lock().push(w))
    });
    let _ = taken("live_site_tabs_folders_created");
    hub.command(LiveCommand::CreateSiteFolder {
        window: private.clone(),
        site: "example.com".into(),
        name: None,
    });
    for site in [
        "",
        "mailto:a@example.com",
        "ftp://example.com",
        "a..example.com",
    ] {
        hub.command(LiveCommand::CreateSiteFolder {
            window: first.clone(),
            site: site.into(),
            name: None,
        });
    }
    hub.command(LiveCommand::CreateFolder {
        window: first.clone(),
        kind: LiveFolderKind::SiteTabs,
        sources: Some(vec![LiveSourceId::Github]),
        name: None,
    });
    assert!(
        hub.snapshot().folders.is_empty(),
        "no folder from a private window, a wrong site or no site"
    );
    assert_eq!(taken("live_site_tabs_folders_created"), 0);
    hub.command(LiveCommand::CreateSiteFolder {
        window: first.clone(),
        site: "https://Example.COM:8443/path?q=1".into(),
        name: None,
    });
    assert_eq!(taken("live_site_tabs_folders_created"), 1);
    let live = hub.snapshot();
    let folder = live.folder_order[0].clone();
    let made = &live.folders[&folder];
    assert_eq!(made.kind, LiveFolderKind::SiteTabs);
    assert_eq!(made.site.as_deref(), Some("example.com"));
    assert_eq!(made.name, "example.com");
    assert!(made.sources.is_empty(), "no sources or accounts");
    hub.refresh_folder(&folder, true);
    hub.command(LiveCommand::Refresh {
        folder: folder.clone(),
        manual: true,
    });
    assert!(hub.due_folders(None).is_empty(), "never polled");
    assert!(hub.due_folders(Some(0)).is_empty());
    assert!(transport.calls.lock().is_empty(), "nothing fetched");
    assert!(!hub.snapshot().items.contains_key(&folder));
    assert_eq!(
        hub.status_text(&folder),
        "Follows your open example.com tabs"
    );

    let listed: Vec<_> = ardia_state::live::site_tabs::folder_tabs(&store.snapshot(), made)
        .into_iter()
        .map(|x| x.tab)
        .collect();
    assert_eq!(listed, vec![here.clone(), there.clone(), twin.clone()]);

    let _ = taken("live_site_tabs_activations");
    store
        .dispatch(Action::FocusWindow {
            window: first.clone(),
        })
        .expect("focus");
    hub.command(LiveCommand::OpenItem {
        window: first.clone(),
        folder: folder.clone(),
        item: twin.as_str().to_owned(),
        background: false,
    });
    let state = store.snapshot();
    assert_eq!(
        state.active_tab(second.as_str()).map(|t| t.id.clone()),
        Some(twin.clone())
    );
    assert_eq!(state.focus_order.first(), Some(second));
    assert_eq!(*raised.lock(), vec![second.clone()]);
    assert_eq!(taken("live_site_tabs_activations"), 1);
    assert_eq!(
        state.tabs.len(),
        store.snapshot().tabs.len(),
        "no tab opened"
    );

    let tabs_before = store.snapshot().tabs.len();
    for missing in [secret.as_str(), elsewhere.as_str(), "no-such-tab", ""] {
        hub.command(LiveCommand::OpenItem {
            window: first.clone(),
            folder: folder.clone(),
            item: missing.to_owned(),
            background: false,
        });
    }
    assert_eq!(
        raised.lock().len(),
        1,
        "a tab outside the folder isn't revealed"
    );
    assert_eq!(store.snapshot().tabs.len(), tabs_before);
    assert_eq!(taken("live_site_tabs_activations"), 0);

    assert!(hub.save_now());
    let saved: Value =
        serde_json::from_slice(&std::fs::read(dir.path().join(CANONICAL_DOC)).expect("read"))
            .expect("json");
    assert_eq!(saved["payload"]["folders"][&folder]["kind"], "siteTabs");
    assert_eq!(saved["payload"]["folders"][&folder]["site"], "example.com");
    assert_eq!(saved["payload"]["folders"][&folder]["sources"], json!([]));
    let written = saved.to_string();
    for tab in [&here, &there, &twin] {
        assert!(!written.contains(tab.as_str()), "matched tabs aren't saved");
    }
    assert!(!written.contains("news.example.com"));
    assert!(!written.contains("8443"));
    let again = hub_with(dir.path(), silent_stub(), Some(Arc::clone(&store)));
    assert_eq!(
        again.snapshot().folders[&folder].site.as_deref(),
        Some("example.com")
    );

    hub.command(LiveCommand::RemoveFolder {
        folder: folder.clone(),
    });
    assert!(hub.snapshot().folders.is_empty());
    let state = store.snapshot();
    for tab in [&here, &there, &twin] {
        assert!(
            state.tabs.contains_key(tab),
            "deleting the folder leaves its tabs open"
        );
    }
}

#[test]
fn revealing_a_tab_in_a_window_showing_another_profile_switches_it_back() {
    let dir = tempfile::tempdir().expect("dir");
    let (store, windows) = store_with_windows(1);
    let window = windows[0].clone();
    let profile = store.snapshot().windows[&window].profile_id.clone();
    let tab = open_tab(&store, &window, "https://example.com/home");
    let work = store
        .dispatch(Action::CreateProfile {
            name: "Work".into(),
            color: None,
            icon: None,
        })
        .ok()
        .and_then(|o| o.profile)
        .expect("a profile");
    store
        .dispatch(Action::SwitchProfile {
            window: window.clone(),
            profile: work,
        })
        .expect("switch");
    let hub = hub_with(dir.path(), silent_stub(), Some(Arc::clone(&store)));
    hub.update(true, |s| {
        s.create_site_folder("lf-x".into(), profile.as_str(), "example.com", 1);
    });
    assert_eq!(
        hub.reveal_site_tab("lf-x", tab.as_str()),
        Some((tab.clone(), window.clone()))
    );
    let state = store.snapshot();
    assert_eq!(state.windows[&window].profile_id, profile);
    assert_eq!(
        state.active_tab(window.as_str()).map(|t| t.id.clone()),
        Some(tab)
    );
}

#[test]
fn a_saved_document_keeps_existing_folders_beside_site_tabs_and_unknown_kinds() {
    let dir = tempfile::tempdir().expect("dir");
    std::fs::write(
        dir.path().join(CANONICAL_DOC),
        json!({"format": 1, "revision": 2, "epoch": "e", "payload": {
            "version": 2,
            "folders": {
                "lf-pr": {"id": "lf-pr", "profileId": "default", "kind": "pullRequests", "name": "Mine", "sources": ["github"]},
                "lf-x": {"id": "lf-x", "profileId": "default", "kind": "siteTabs", "name": "Birds", "site": "x.com", "sources": ["github"]},
                "lf-new": {"id": "lf-new", "profileId": "default", "kind": "somethingNewer", "name": "Later"}
            },
            "folderOrder": ["lf-pr", "lf-x", "lf-new"],
            "items": {"lf-x": [{"id": "t", "source": "github", "url": "https://x.com/a", "title": "A"}]},
            "unread": {"lf-x": ["t"]},
            "known": {"lf-x": ["t"]}
        }})
        .to_string(),
    )
    .expect("write");
    let hub = hub_with(dir.path(), silent_stub(), None);
    let live = hub.snapshot();
    assert_eq!(
        live.folder_order,
        vec!["lf-pr".to_owned(), "lf-x".to_owned()]
    );
    assert_eq!(live.folders["lf-pr"].sources, vec![LiveSourceId::Github]);
    assert_eq!(live.folders["lf-x"].name, "Birds");
    assert_eq!(live.folders["lf-x"].site.as_deref(), Some("x.com"));
    assert!(live.folders["lf-x"].sources.is_empty());
    assert!(!live.items.contains_key("lf-x"));
    assert!(!live.unread.contains_key("lf-x"));
    assert!(!live.known.contains_key("lf-x"));
}

#[test]
fn revealing_a_frozen_shared_top_app_returns_the_tab_its_window_shows() {
    let dir = tempfile::tempdir().expect("dir");
    let mut state = ardia_state::BrowserState::from_session(
        ardia_state::persistence::session::SessionData::fresh(
            ardia_state::persistence::session::LoadOptions::default(),
        ),
        1_795_000_000_000,
    );
    let work = ardia_state::ProfileId::new("work");
    let mut profile = ardia_state::profiles::Profile::new(
        work.clone(),
        "Work",
        ardia_theme::ProfileColor::Plum,
        0,
    );
    profile.share_top_apps = true;
    profile.data_id = Some(ardia_state::ProfileId::default_profile().to_string());
    Arc::make_mut(&mut state.profiles).insert(work.clone(), Arc::new(profile));
    Arc::make_mut(&mut state.profile_order).push(work.clone());
    let store = Arc::new(BrowserStore::in_memory(
        state,
        ardia_state::ids::IdGen::with_launch("sitetop"),
    ));
    let window = |store: &BrowserStore| {
        store
            .dispatch(Action::OpenWindow {
                kind: WindowKind::Main,
                profile: None,
                url: None,
                frame: None,
            })
            .ok()
            .and_then(|o| o.window)
            .expect("a window")
    };
    let home = window(&store);
    let work_window = window(&store);
    store
        .dispatch(Action::UpdateProfile {
            profile: ardia_state::ProfileId::default_profile(),
            patch: ardia_state::actions::ProfilePatch {
                share_top_apps: Some(true),
                ..Default::default()
            },
        })
        .expect("share top apps");
    store
        .dispatch(Action::SwitchProfile {
            window: work_window.clone(),
            profile: work.clone(),
        })
        .expect("switch");
    let holder = store
        .dispatch(Action::NewTab {
            window: home.clone(),
            tab: NewTab {
                url: Some("https://example.com/app".into()),
                pin: Some(ardia_state::model::TabPin::TILE),
                ..NewTab::default()
            },
        })
        .ok()
        .and_then(|o| o.tab)
        .expect("a top app");
    store
        .dispatch(Action::ActivateTab {
            tab: holder.clone(),
        })
        .expect("activate the holder");
    let hub = hub_with(dir.path(), silent_stub(), Some(Arc::clone(&store)));
    let ran: Arc<Mutex<Vec<String>>> = Arc::default();
    hub.set_action_runner({
        let store = Arc::clone(&store);
        let ran = Arc::clone(&ran);
        Arc::new(move |action: Action| {
            ran.lock().push(format!("{action:?}"));
            store.dispatch(action).is_ok()
        })
    });
    hub.update(true, |s| {
        s.create_site_folder("lf-top".into(), work.as_str(), "example.com", 1);
    });
    let listed = ardia_state::live::site_tabs::folder_tabs(
        &store.snapshot(),
        &hub.snapshot().folders["lf-top"],
    );
    let [copy] = listed.as_slice() else {
        panic!("the work folder lists the frozen copy: {listed:?}");
    };
    assert_ne!(copy.tab, holder);

    let shown = hub
        .reveal_site_tab("lf-top", copy.tab.as_str())
        .expect("revealed");
    let state = store.snapshot();
    assert_eq!(shown, (holder.clone(), work_window.clone()));
    assert_eq!(
        state.windows[&work_window].active_tab(),
        Some(&shown.0),
        "the returned tab is the one the window shows"
    );
    assert_eq!(state.tabs[&shown.0].window_id, shown.1);
    assert_eq!(state.tabs[&copy.tab].window_id, home);
    assert!(
        ran.lock().iter().any(|a| a.starts_with("ActivateTab")),
        "activation goes through the coordinator's runner"
    );
}
