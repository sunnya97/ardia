use ardia_state::ProfileId;
use gpui::{AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, div};
use serde_json::Value;

use crate::msg::Msg;
use crate::primitives::controls::{IconButton, PushButton};
use crate::primitives::icons::Icon;
use crate::primitives::list::group;
use crate::settings::SettingsWindowView;
use crate::settings::data::{SettingsCall, SettingsQuery};
use crate::settings::subpages::{COMMAND, TitleLine, header, row, site_icon, tagged};

pub const OPEN_INSTALLED_APPS: &str = "settings:sub:open:installedApps";
pub const EXPLAINS: &str = "Installed with File › Install Page as App. Manage opens an app's page, where you can uninstall it.";
pub const EMPTY: &str = "Open a site, then choose File › Install Page as App.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledWebApp {
    pub name: String,
    pub path: String,
    pub url: String,
    pub profile: ProfileId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstalledAppAction {
    Open,
    Reveal,
    Manage,
}

impl InstalledAppAction {
    const ALL: [Self; 3] = [Self::Open, Self::Reveal, Self::Manage];

    fn key(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Reveal => "reveal",
            Self::Manage => "manage",
        }
    }

    fn failure(self) -> &'static str {
        match self {
            Self::Open => "That app didn't open.",
            Self::Reveal => "That app couldn't be shown in Finder.",
            Self::Manage => "That app's page didn't open.",
        }
    }
}

pub fn installed_apps_of(value: &Value) -> Vec<InstalledWebApp> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|app| {
            let text = |key: &str| app.get(key).and_then(Value::as_str).map(str::to_owned);
            Some(InstalledWebApp {
                name: text("name")?,
                path: text("path")?,
                url: text("url")?,
                profile: ProfileId::new(text("profile")?),
            })
        })
        .collect()
}

fn command_for(action: InstalledAppAction, path: &str) -> Msg {
    Msg::Command(SharedString::from(format!(
        "{COMMAND}installedApp:{}:{path}",
        action.key()
    )))
}

pub(crate) fn page(view: &SettingsWindowView) -> AnyElement {
    let p = view.look.p;
    let apps = view
        .host
        .settings_value(&SettingsQuery::InstalledApps)
        .map(|value| installed_apps_of(&value))
        .unwrap_or_default();
    let note = view.sub.installed_apps_note.unwrap_or(EXPLAINS);
    let rows: Vec<AnyElement> = if apps.is_empty() {
        vec![tagged(
            "installed-apps-none".into(),
            row("installed-apps-none", &p)
                .title(crate::i18n::t("No installed apps yet"))
                .description(crate::i18n::tr(EMPTY).to_owned()),
        )]
    } else {
        apps.iter().map(|app| app_row(view, app)).collect()
    };
    div()
        .flex()
        .flex_col()
        .child(header(
            &p,
            crate::i18n::t("On this Mac"),
            Some(crate::i18n::tr(note).to_owned().into()),
            None,
        ))
        .child(group(&p, rows))
        .into_any_element()
}

fn app_row(view: &SettingsWindowView, app: &InstalledWebApp) -> AnyElement {
    let p = view.look.p;
    let id = |part: &str| SharedString::from(format!("installed-app-{part}:{}", app.path));
    let click = |action| view.emit.click(command_for(action, &app.path));
    tagged(
        format!("installed-app:{}", app.name),
        row(id("row"), &p)
            .icon(site_icon(view, &app.profile, &app.url, 16.))
            .title_line(app.name.clone())
            .description(crate::settings::data::site_label(&app.url))
            .child(
                IconButton::new(id("reveal"), Icon::Folder, &p)
                    .size(ardia_theme::tokens::icon_button::M)
                    .tooltip("Show in Finder", &p)
                    .on_click(click(InstalledAppAction::Reveal)),
            )
            .child(
                PushButton::new(id("open"), crate::i18n::t("Open"), &p)
                    .on_click(click(InstalledAppAction::Open)),
            )
            .child(
                PushButton::new(id("manage"), crate::i18n::t("Manage"), &p)
                    .on_click(click(InstalledAppAction::Manage)),
            ),
    )
}

pub(crate) fn run(
    view: &mut SettingsWindowView,
    rest: &str,
    cx: &mut Context<SettingsWindowView>,
) -> bool {
    let Some((key, path)) = rest
        .strip_prefix("installedApp:")
        .and_then(|rest| rest.split_once(':'))
    else {
        return false;
    };
    let Some(action) = InstalledAppAction::ALL
        .into_iter()
        .find(|action| action.key() == key)
    else {
        return true;
    };
    view.sub.installed_apps_note = None;
    let reply = view.host.settings_call(SettingsCall::InstalledApp {
        path: path.to_owned(),
        action,
    });
    cx.spawn(async move |this, cx| {
        let failed = !matches!(reply.await, Ok(Ok(_)));
        let _ = this.update(cx, |view, cx| {
            view.sub.installed_apps_note = failed.then(|| action.failure());
            cx.notify();
        });
    })
    .detach();
    true
}
