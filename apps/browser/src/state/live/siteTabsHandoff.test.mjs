import assert from "node:assert/strict";
import { test } from "node:test";
const { S, socketClient, controlOn } = await import("../automation/fixtures/socketHarness.mjs");
const { useBrowser } = await import("../browser/store.ts");
const { activeTabId } = await import("../browser/model.ts");
const { startPinHandoff, pinHandOffOf } = await import("../pins/pinHandoff.ts");
const { activateSiteTab, siteTabIds } = await import("./siteTabs.ts");
const { live } = await import("./store.ts");

startPinHandoff();

async function sharedTopAppAcrossProfiles() {
  S().hydrate({});
  await controlOn();
  const w1 = S().createWindow({ url: "https://one.example/" });
  const w2 = S().createWindow({ url: "https://two.example/" });
  const p1 = S().windows[w1].profileId;
  const at = Date.now();
  const base = { url: "https://mail.example/inbox", title: "Inbox", favicon: null, muted: false, zoom: 1, customTitle: null, customIcon: null, pinnedUrl: "https://mail.example/inbox", openerId: null, createdAt: at, lastActiveAt: at, pinKey: "mail", pin: { as: "tile" } };
  const holder = { ...base, id: "holder", windowId: w1, profileId: p1, page: { kind: "loaded", nav: { url: base.url, seq: 1 } } };
  const copy = { ...base, id: "copy", windowId: w2, profileId: "second", page: { kind: "idle" } };
  useBrowser.setState((s) => ({
    tabs: { ...s.tabs, holder, copy },
    windows: {
      ...s.windows,
      [w1]: { ...s.windows[w1], tabIds: [...s.windows[w1].tabIds, "holder"] },
      [w2]: { ...s.windows[w2], profileId: "second", tabIds: [...s.windows[w2].tabIds, "copy"] },
    },
    profiles: { ...s.profiles, [p1]: { ...s.profiles[p1], shareTopApps: true, dataId: "shared" }, second: { ...s.profiles[p1], id: "second", name: "Second", shareTopApps: true, dataId: "shared" } },
    profileOrder: [...s.profileOrder, "second"],
  }));
  return { w1, w2 };
}

test("live.open on a shared Top App whose page another profile holds waits for the handoff and reports the tab now shown in its window", async () => {
  const { w1, w2 } = await sharedTopAppAcrossProfiles();
  const { ok } = socketClient(93);
  const folder = await ok("live.create", { profile: "second", kind: "siteTabs", site: "mail.example" });
  const page = await ok("live.items", { folder: folder.id });
  assert.deepEqual(page.items.map((it) => [it.tab, it.window]), [["copy", w2]], "the second profile lists its own copy");
  const opened = await ok("live.open", { folder: folder.id, item: "copy" });
  assert.equal(S().tabs.holder.windowId, w2, "the page moved into the copy's window");
  assert.equal(S().tabs.copy.windowId, w1, "and the ids swapped");
  assert.deepEqual(opened, { tab: "holder", window: w2 }, "the result names the tab that is shown, where it is");
  assert.equal(activeTabId(S(), w2), "holder");
  assert.deepEqual(siteTabIds(S(), "second", "mail.example"), ["holder"], "the folder now lists the tab holding the page");
  await ok("live.remove", { folder: folder.id });
  assert.ok(!live().folders[folder.id]);
});

test("a sidebar activation of the same copy goes through the normal switch, and its handoff is asynchronous", async () => {
  const { w2 } = await sharedTopAppAcrossProfiles();
  assert.equal(activateSiteTab("copy", "second", "mail.example"), true);
  const flight = pinHandOffOf(`second\u0001mail`);
  assert.ok(flight, "the handoff is in flight, not yet committed");
  assert.equal(S().tabs.copy.windowId, w2);
  assert.equal(await flight, true);
  assert.equal(activeTabId(S(), w2), "holder");
});
