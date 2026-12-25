use std::time::Instant;

use ardia_state::{Action, BrowserState, ProfileId};
use ardia_ui::settings::data::CallReply;
use ardia_ui::settings::subpages::installed_apps::InstalledAppAction;
use futures::channel::oneshot;
use serde_json::{Value, json};

use super::shims::{self, ListedShim};
use crate::coordinator::AppCoordinator;

const GONE: &str = "the app isn't installed anymore";

pub(super) struct ManagedApp {
    pub shim: ListedShim,
    pub profile: ProfileId,
}

pub(super) fn managed_apps(state: &BrowserState, shims: Vec<ListedShim>) -> Vec<ManagedApp> {
    shims
        .into_iter()
        .filter_map(|shim| {
            let profile = state.profile_order.iter().find(|profile| {
                let folder =
                    crate::reconcile::chromium_profile_folder(&state.engine_profile(profile));
                shim.belongs_to(&folder)
            })?;
            Some(ManagedApp {
                profile: profile.clone(),
                shim,
            })
        })
        .collect()
}

pub(super) fn app_page_url(app_id: &str) -> Option<String> {
    let valid = app_id.len() == 32 && app_id.bytes().all(|byte| matches!(byte, b'a'..=b'p'));
    valid.then(|| format!("chrome://app-settings/{app_id}"))
}

impl AppCoordinator {
    pub(crate) fn installed_apps_for_settings(&self) -> Value {
        let apps = self.managed_installed_apps();
        json!(
            apps.iter()
                .map(|app| {
                    json!({
                        "name": app.shim.name,
                        "path": app.shim.path,
                        "url": app.shim.origin,
                        "profile": app.profile.as_str(),
                    })
                })
                .collect::<Vec<_>>()
        )
    }

    fn managed_installed_apps(&self) -> Vec<ManagedApp> {
        let state = self.store.snapshot();
        let Some(folder) = Self::SUPPORTS_APP_SHIMS
            .then(|| state.profile_order.first())
            .flatten()
            .and_then(|profile| self.shims_folder(&state, profile))
        else {
            return Vec::new();
        };
        let (listed, stale) = shims::listed(&folder, Instant::now());
        if stale {
            self.read_shims_later(folder);
        }
        managed_apps(&state, listed)
    }

    pub(crate) fn run_installed_app_action(
        &self,
        path: &str,
        action: InstalledAppAction,
    ) -> CallReply {
        let (answer, reply) = oneshot::channel();
        let app = self
            .managed_installed_apps()
            .into_iter()
            .find(|app| app.shim.path.to_string_lossy() == path);
        let Some(app) = app else {
            let _ = answer.send(Err(GONE.to_owned()));
            return reply;
        };
        let opening = match action {
            InstalledAppAction::Open => crate::native_ui::open_file_path(path),
            InstalledAppAction::Reveal => crate::native_ui::shell::reveal_path_result(path),
            InstalledAppAction::Manage => {
                let opened = app
                    .shim
                    .app_id
                    .as_deref()
                    .and_then(app_page_url)
                    .is_some_and(|url| self.open_app_page(&app.profile, url));
                Box::pin(std::future::ready(opened))
            }
        };
        self.spawn(async move {
            let result = if opening.await {
                Ok(Value::Null)
            } else {
                Err(GONE.to_owned())
            };
            let _ = answer.send(result);
        });
        reply
    }

    fn open_app_page(&self, profile: &ProfileId, url: String) -> bool {
        let Some(window) = self.import_window(profile) else {
            return false;
        };
        let action = Action::NewTab {
            window: window.clone(),
            tab: ardia_state::actions::NewTab {
                url: Some(url),
                profile: Some(profile.clone()),
                ..ardia_state::actions::NewTab::default()
            },
        };
        self.show_held_windows_clicked_into(&action);
        let opened = self
            .dispatch_quietly(action)
            .and_then(|outcome| outcome.tab)
            .is_some();
        self.dispatch_quietly(Action::FocusWindow { window });
        opened
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_app_id_makes_an_app_page_address() {
        assert_eq!(
            app_page_url("bbdeiblfgdokhlblpgeaokenkfknecgl").as_deref(),
            Some("chrome://app-settings/bbdeiblfgdokhlblpgeaokenkfknecgl")
        );
        for bad in [
            "",
            "bbdeiblfgdokhlblpgeaokenkfknecg",
            "bbdeiblfgdokhlblpgeaokenkfknecgz",
            "../settings/bbdeiblfgdokhlblpgea",
        ] {
            assert_eq!(app_page_url(bad), None, "{bad}");
        }
    }
}
