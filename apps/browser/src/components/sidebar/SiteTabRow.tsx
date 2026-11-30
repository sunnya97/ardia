import { memo, useCallback } from "react";
import { Pressable, View } from "react-native";
import { useTab } from "../../state/browser/hooks";
import { tabTitle } from "../../state/browser/model";
import { activateSiteTab } from "../../state/live/siteTabs";
import { useIsActiveIn } from "../../state/sidebar/hooks";
import { dismissHover } from "../../state/sidebar/hover";
import { registerRow } from "../../state/sidebar/sidebarUi";
import { HoverFill, ink, radius, withAlpha } from "../ui";
import { Squish, useSquish } from "../ui/Squish";
import { hex, useTheme } from "../ui/theme";
import { useRowHover } from "./hoverController";
import { useSidebarRowLook } from "./rowLook";
import { SidebarRowLabel, SidebarRowSurface } from "./SidebarRow";
import { TabIcon } from "./TabIcon";
import { useSidebarTokens } from "./tokens";

export const siteTabRowKey = (tabId: string) => `sitetab:${tabId}`;

const rowRegistryKey = (folderId: string, tabId: string) => `sitetab|${folderId}|${tabId}`;

export const SiteTabRow = memo(function SiteTabRow({ folderId, tabId, profileId, site, windowId }: { folderId: string; tabId: string; profileId: string; site: string; windowId: string }) {
  const theme = useTheme();
  const tokens = useSidebarTokens();
  const { quiet } = useSidebarRowLook();
  const title = useTab(tabId, (t) => (t ? tabTitle(t) : null));
  const url = useTab(tabId, (t) => t?.url ?? "");
  const favicon = useTab(tabId, (t) => t?.favicon ?? null);
  const customIcon = useTab(tabId, (t) => t?.customIcon ?? null);
  const active = useIsActiveIn(windowId, profileId, tabId);
  const { hovered, hoverProps } = useRowHover(windowId, null);
  const squish = useSquish("row");
  const register = useCallback((v: View | null) => registerRow(windowId, rowRegistryKey(folderId, tabId), v), [windowId, folderId, tabId]);
  if (title === null) return null;
  const fill = active ? (quiet ? tokens.quietWash : theme.tabSelected) : ink.clear;
  const hoverFill = quiet ? tokens.quietHover : theme.tabHover;
  const pressedFill = quiet ? tokens.quietPressed : theme.tabPressed;
  const titleColor = quiet ? hex(withAlpha(theme.textTab, active ? tokens.quietActiveText : tokens.quietText)) : active ? theme.rowSelectedText : theme.textTab;

  return (
    <View ref={register} {...hoverProps}>
      <Pressable
        onPressIn={squish.onPressIn}
        onPressOut={squish.onPressOut}
        tooltip={url ? `${title}\n${url}` : title}
        accessibilityRole="button"
        accessibilityLabel={title}
        accessibilityState={{ selected: active }}
        onPress={() => {
          dismissHover();
          activateSiteTab(tabId, profileId, site);
        }}
      >
        {({ pressed }) => (
          <Squish scale={squish.scale}>
            <HoverFill shown={!active && (hovered || pressed)} instant={active} color={pressed ? pressedFill : hoverFill} radius={radius.chrome} />
            <SidebarRowSurface fill={fill} selected={active && !quiet} border={active && !quiet ? 0.5 : 0}>
              <TabIcon tabId={tabId} url={url} favicon={favicon} icon={customIcon} profileId={profileId} />
              <SidebarRowLabel text={title} color={titleColor} compact={quiet} />
            </SidebarRowSurface>
          </Squish>
        )}
      </Pressable>
    </View>
  );
});
