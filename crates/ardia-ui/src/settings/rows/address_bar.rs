use super::{Control, Options, Pane, Row, When, row};

const BUTTON_MODES: Options = &[("hover", "Show on hover"), ("always", "Always show")];

pub(super) const COMPACT: Row = row(
    "appearance.compactToolbar",
    Pane::Appearance,
    "Toolbar",
    "Compact toolbar",
    Control::Toggle("compactToolbar"),
)
.says("A shorter toolbar, so pages get more room.")
.keys("toolbar height smaller toolbar thin toolbar slim dense helium video 16:9 black bars url bar")
.when(
    When::ToolbarAddress,
    "Put the address in the toolbar and turn off Minimalism mode",
);

pub(super) const BUTTONS: Row = row(
    "appearance.addressBarButtons",
    Pane::Appearance,
    "Toolbar",
    "Address bar buttons",
    Control::Popup("addressBarButtons", BUTTON_MODES),
)
.says("Show on hover hides them until you point at the address bar.")
.keys("hover always show always visible site controls split view bookmark copy url buttons icons extensions pinned extensions clean arc url bar location bar")
.when(When::StandardLayout, "Turn off Minimalism mode to use this");

pub(super) const EXTENSIONS_BELOW: Row = row(
    "appearance.extensionsBelowAddress",
    Pane::Appearance,
    "Toolbar",
    "Extensions below the address bar",
    Control::Toggle("extensionsBelowAddress"),
)
.says("Shows pinned extensions in their own row in the sidebar.")
.keys("pinned extensions extension bar extension row mini buttons arc sidebar url bar icons badges")
.when(
    When::AddressInSidebar,
    "Put the address in the sidebar and turn off Minimalism mode",
);
