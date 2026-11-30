import { useShallow } from "zustand/react/shallow";
import { useBrowser, type BrowserState } from "../browser/store";
import { switchToTab } from "../browser/actions";
import { activeTabId, familyKeyOf, isIncognitoProfile } from "../browser/model";
import type { Tab } from "../browser/types";
import { hasPage } from "../tabs/pageSession";
import { shares } from "../pins/pinShare";
import { pinHandOffOf } from "../pins/pinHandoff";
import { isRegularWindow } from "../windows/small";
import { noteSiteTabActivation } from "../telemetry/liveSiteTabs";
import { hostInSite, webHostOfUrl } from "./siteHost";

const hostByTab = new WeakMap<Tab, string | null>();

function tabHost(tab: Tab): string | null {
  if (hostByTab.has(tab)) return hostByTab.get(tab)!;
  const host = webHostOfUrl(tab.url);
  hostByTab.set(tab, host);
  return host;
}

const preferred = (a: Tab, b: Tab) => (hasPage(a) !== hasPage(b) ? hasPage(a) : a.lastActiveAt > b.lastActiveAt);

function computeSiteTabIds(s: BrowserState, profileId: string, site: string): string[] {
  const found: Tab[] = [];
  const families = new Map<string, number>();
  for (const windowId of s.windowOrder) {
    const w = s.windows[windowId];
    if (!isRegularWindow(w)) continue;
    for (const id of w.tabIds) {
      const tab = s.tabs[id];
      if (!tab || tab.windowId !== windowId || tab.profileId !== profileId || !hostInSite(tabHost(tab), site)) continue;
      if (!shares(s, tab)) {
        found.push(tab);
        continue;
      }
      const family = familyKeyOf(tab);
      const at = families.get(family);
      if (at === undefined) {
        families.set(family, found.length);
        found.push(tab);
      } else if (preferred(tab, found[at]!)) found[at] = tab;
    }
  }
  return found.map((t) => t.id);
}

const NONE: string[] = [];
const INPUTS = ["windows", "windowOrder", "groups", "peeks", "splits", "settings"] as const;
type Input = BrowserState[(typeof INPUTS)[number]];
const listsByTabs = new WeakMap<BrowserState["tabs"], { inputs: Input[]; lists: Map<string, string[]> }>();

export function siteTabIds(s: BrowserState, profileId: string, site: string | null | undefined): string[] {
  if (!site || !profileId || isIncognitoProfile(profileId)) return NONE;
  let cached = listsByTabs.get(s.tabs);
  if (!cached || !cached.inputs.every((value, i) => value === s[INPUTS[i]!])) {
    cached = { inputs: INPUTS.map((key) => s[key]), lists: new Map() };
    listsByTabs.set(s.tabs, cached);
  }
  const key = `${profileId}\n${site}`;
  const existing = cached.lists.get(key);
  if (existing) return existing;
  const ids = computeSiteTabIds(s, profileId, site);
  cached.lists.set(key, ids);
  return ids;
}

export const useSiteTabIds = (profileId: string, site: string | null | undefined): string[] => useBrowser(useShallow((s) => siteTabIds(s, profileId, site)));

export function activateSiteTab(tabId: string, profileId: string, site: string | null | undefined): boolean {
  if (!siteTabIds(useBrowser.getState(), profileId, site).includes(tabId)) return false;
  switchToTab(tabId);
  noteSiteTabActivation();
  return true;
}

export async function showSiteTab(tabId: string, profileId: string, site: string | null | undefined): Promise<{ tab: string; window: string } | null> {
  const picked = useBrowser.getState().tabs[tabId];
  if (!picked || !activateSiteTab(tabId, profileId, site)) return null;
  const family = familyKeyOf(picked);
  const handoff = pinHandOffOf(family);
  if (handoff && !(await handoff)) return null;
  const s = useBrowser.getState();
  const shownId = activeTabId(s, picked.windowId);
  const shown = shownId ? s.tabs[shownId] : undefined;
  return shown && familyKeyOf(shown) === family ? { tab: shown.id, window: shown.windowId } : null;
}

export function activeSiteOf(windowId: string, s: BrowserState = useBrowser.getState()): string | null {
  const tabId = activeTabId(s, windowId);
  const tab = tabId ? s.tabs[tabId] : undefined;
  return tab ? webHostOfUrl(tab.url) : null;
}
