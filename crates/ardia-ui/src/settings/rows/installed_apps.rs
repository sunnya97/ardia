use super::super::platform_rows::MAC_ONLY;
use super::{Act, Control, Pane, Row, row};

pub(super) const OPEN_LINKS: Row = row(
    "tabs.openLinksInApps",
    Pane::Tabs,
    "Links",
    "Open links in installed apps",
    Control::Toggle("openLinksInApps"),
)
.says("Links to a site you installed as an app open in that app.")
.keys("installed app pwa web app open links target blank new tab external links site installed")
.when(MAC_ONLY, "");

pub(super) const MANAGE: Row = row(
    "tabs.installedApps",
    Pane::Tabs,
    "Links",
    "Installed apps",
    Control::Link(Act::Command(
        crate::settings::subpages::installed_apps::OPEN_INSTALLED_APPS,
    )),
)
.says("Open, find or uninstall sites you installed as apps.")
.keys("installed apps pwa web app mac app uninstall remove delete manage standalone dock install page as app")
.when(MAC_ONLY, "");
