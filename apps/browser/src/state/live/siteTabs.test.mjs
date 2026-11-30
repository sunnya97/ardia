import assert from "node:assert/strict";
import { after, test } from "node:test";
import { readFileSync } from "node:fs";
import { URL_SCHEMES } from "../../../../../scripts/security/hostile-inputs.mjs";
const SHARED_HOSTS = JSON.parse(readFileSync(new URL("../../../../../tests/fixtures/site-tab-hosts.json", import.meta.url), "utf8"));
const { S, socketClient, controlOn } = await import("../automation/fixtures/socketHarness.mjs");
const { setConsentPeriod } = await import("../telemetry/consentPeriod.ts");
setConsentPeriod(true, "site-tabs-test");
const { shellNativeModules } = await import("../../test-native/shell.ts");
const { openSidebarMenu } = await import("../sidebar/sidebarMenu.ts");
const { openLiveFolderMenu } = await import("../sidebar/liveMenus.ts");
const { refreshFolder, deleteLiveFolder, newLiveFolder } = await import("./engine.ts");
const { live, removeFolder } = await import("./store.ts");
const { restoredFolders } = await import("./folderDefaults.ts");
const { activateSiteTab, siteTabIds } = await import("./siteTabs.ts");
const { isSiteTabUrl, normalizeSite } = await import("./siteHost.ts");
const { takeLiveHideCounts } = await import("../telemetry/liveHides.ts");
const { focusedWindowOf } = await import("../windows/ui.ts");
const { activeTabId } = await import("../browser/model.ts");
const { liveFolderIcon } = await import("./sources.ts");

const WORK = { id: "work", name: "Work", color: "blue", icon: null, createdAt: 1 };
const menus = shellNativeModules.ArdiaMenus;
const dialogs = shellNativeModules.ArdiaDialogs;
const realShowMenu = menus.showMenu;
const realPrompt = dialogs.prompt;
after(() => {
  menus.showMenu = realShowMenu;
  dialogs.prompt = realPrompt;
  S().updateSettings({ cliControl: false });
});

const committed = (tabId, url, title = "Page") => S().updateTab(tabId, { url, title });

function openTab(windowId, url) {
  const id = S().newTab(windowId, { url, background: true });
  committed(id, url);
  return id;
}

function answering(answers) {
  const asked = [];
  dialogs.prompt = (options) => {
    asked.push(options);
    return Promise.resolve(answers.length ? answers.shift() : null);
  };
  return asked;
}

async function pickFromSidebarMenu(windowId, path) {
  menus.showMenu = (shown) => {
    let items = shown;
    let picked;
    for (const id of path) {
      picked = items.find((it) => it.id === id);
      items = picked?.children ?? [];
    }
    return Promise.resolve(picked?.id ?? null);
  };
  try {
    await openSidebarMenu(windowId);
  } finally {
    menus.showMenu = realShowMenu;
  }
  await new Promise((resolve) => setTimeout(resolve, 0));
}

async function createFromPrompt(windowId, answers) {
  const asked = answering([...answers]);
  const before = live().folderOrder.length;
  await pickFromSidebarMenu(windowId, ["live", "live:siteTabs"]);
  dialogs.prompt = realPrompt;
  return { asked, folderId: live().folderOrder.length > before ? live().folderOrder.at(-1) : null };
}

async function setup() {
  S().hydrate({});
  S().hydrate({ profiles: { ...S().profiles, work: WORK }, profileOrder: [...S().profileOrder, "work"] });
  await controlOn();
  const windowId = S().createWindow({ url: "https://start.example/" });
  return { windowId, profileId: S().windows[windowId].profileId };
}

const siteFolder = (profileId, site) => {
  const id = live().folderOrder.find((f) => live().folders[f]?.site === site && live().folders[f]?.profileId === profileId);
  return id ? live().folders[id] : null;
};

test("a site is typed as a hostname or an http(s) URL and kept as its lowercase ASCII hostname", () => {
  for (const [input, site] of SHARED_HOSTS) assert.equal(normalizeSite(input), site, `shared vector ${JSON.stringify(input)}`);
  const cases = {
    "  Example.COM  ": "example.com",
    "http://example.com": "example.com",
    "münchen.de": "xn--mnchen-3ya.de",
    "http://127.0.0.1:8080/": "127.0.0.1",
    "[::1]": "[::1]",
    "a-b.co.uk": "a-b.co.uk",
    "example.com\\path": "example.com",
  };
  for (const [input, site] of Object.entries(cases)) assert.equal(normalizeSite(input), site, input);
  assert.equal(normalizeSite(`${"a.".repeat(125)}com`), `${"a.".repeat(125)}com`, "253 characters is the longest hostname");
  for (const input of ["", "   ", "ftp://example.com", "chrome://settings", "javascript:alert(1)", "data:text/html,hi", "mailto:a@example.com", "https://user:pass@example.com/", "-bad.com", "bad-.com", ".example.com", "example.com..", "under_score.com", "x".repeat(64) + ".com", `${"a.".repeat(125)}comx`, `example.com/${"a".repeat(2048)}`, "::1", null, 42, {}]) {
    assert.equal(normalizeSite(input), null, String(input).slice(0, 80));
  }
});

test("a tab belongs to a site on that host or a subdomain, at a label boundary, and an IP only exactly", () => {
  assert.ok(isSiteTabUrl("https://example.com/x", "example.com"));
  assert.ok(isSiteTabUrl("https://user@example.com:8443/x", "example.com"));
  assert.ok(!isSiteTabUrl("https://example.com@elsewhere.test/x", "example.com"));
  assert.ok(isSiteTabUrl("http://a.b.example.com:81/", "example.com"));
  assert.ok(isSiteTabUrl("https://EXAMPLE.com./", "example.com"));
  assert.ok(isSiteTabUrl("https://www.example.com/", "example.com"));
  assert.ok(!isSiteTabUrl("https://example.com/", "www.example.com"), "www is kept, so the bare host isn't in it");
  assert.ok(isSiteTabUrl("https://m.www.example.com/", "www.example.com"));
  for (const url of ["https://notexample.com/", "https://example.com.evil.test/", "https://evil.test/example.com", "https://example.co/", "ftp://example.com/", "chrome://example.com", "not a url", "", "https://.example.com/", "https://a..example.com/"]) assert.ok(!isSiteTabUrl(url, "example.com"), url);
  assert.ok(isSiteTabUrl("http://127.0.0.1:3000/", "127.0.0.1"));
  assert.ok(!isSiteTabUrl("http://127.0.0.10/", "127.0.0.1"));
  assert.ok(!isSiteTabUrl("http://1.127.0.0.1/", "127.0.0.1"));
  assert.ok(isSiteTabUrl("http://[::1]:8080/", "[::1]"));
  assert.ok(isSiteTabUrl("http://app.localhost:5173/", "localhost"));
  assert.ok(isSiteTabUrl("https://xn--mnchen-3ya.de/", "xn--mnchen-3ya.de"));
  assert.ok(isSiteTabUrl("https://münchen.de/", "xn--mnchen-3ya.de"));
});

test("the host comes from the address itself, not the platform URL: on React Native's regex URL a query holding an @ moves nothing", async () => {
  const real = globalThis.URL;
  globalThis.URL = class {
    constructor(url) {
      this._url = url;
    }
    get protocol() {
      return /^([a-z][a-z0-9+.-]*:)/i.exec(this._url)?.[1] ?? "";
    }
    get hostname() {
      return this._url.match(/^https?:\/\/(?:[^@]+@)?([^:/?#]+)/)?.[1] ?? "";
    }
    get username() {
      return "";
    }
    get password() {
      return "";
    }
  };
  try {
    const address = "https://miner.example/?user=alice@other.example";
    assert.equal(new URL(address).hostname, "other.example", "React Native's URL (Libraries/Blob/URL.js) reads the wrong host here");
    assert.ok(!isSiteTabUrl(address, "other.example"), "the tab isn't listed under the host in its query");
    assert.ok(isSiteTabUrl(address, "miner.example"));
    assert.equal(normalizeSite(address), "miner.example");
    assert.equal(normalizeSite("https://miner.example/#a@other.example"), "miner.example");
    const { windowId, profileId } = await setup();
    const tab = openTab(windowId, address);
    assert.deepEqual(siteTabIds(S(), profileId, "other.example"), []);
    assert.deepEqual(siteTabIds(S(), profileId, "miner.example"), [tab]);
    S().closeTabs([tab]);
  } finally {
    globalThis.URL = real;
  }
});

test("New Live Folder › Site Tabs… asks for the site, starting from the active tab's host, and makes a sourceless folder named for it", async () => {
  const { windowId, profileId } = await setup();
  const active = S().newTab(windowId, { url: "https://Shop.Example.org/cart?id=1" });
  committed(active, "https://Shop.Example.org/cart?id=1");
  takeLiveHideCounts();
  const { asked, folderId } = await createFromPrompt(windowId, ["https://news.example.net/today"]);
  assert.equal(asked.length, 1);
  assert.equal(asked[0].value, "shop.example.org", "the active tab's hostname is offered");
  assert.equal(asked[0].windowId, windowId);
  const folder = live().folders[folderId];
  assert.equal(folder.kind, "siteTabs");
  assert.equal(folder.site, "news.example.net");
  assert.equal(folder.name, "news.example.net");
  assert.equal(folder.profileId, profileId);
  assert.deepEqual(folder.sources, []);
  assert.equal(live().status[folderId].state, "idle");
  assert.deepEqual(liveFolderIcon(folder), { site: "", icon: "symbol:globe" }, "a built-in globe, no site icon fetched");
  const tab = openTab(windowId, "https://news.example.net/a");
  await refreshFolder(folderId);
  assert.equal(live().status[folderId].lastFetch, null, "a refresh never fetches");
  assert.equal(live().items[folderId], undefined, "no items or tab ids are stored");
  assert.deepEqual(siteTabIds(S(), profileId, folder.site), [tab]);
  assert.equal(takeLiveHideCounts().live_site_tabs_folders_created, 1);
  menus.showMenu = (shown) => {
    assert.deepEqual(shown.filter((it) => it.id).map((it) => it.id), ["customize", "delete"], "no refresh, sources or filters");
    return Promise.resolve(null);
  };
  await openLiveFolderMenu(windowId, folderId);
  menus.showMenu = realShowMenu;
  S().closeTabs([tab, active]);
  removeFolder(folderId);
});

test("cancelling the prompt makes nothing, and a bad site asks again keeping what was typed", async () => {
  const { windowId } = await setup();
  const blank = S().newTab(windowId, { url: "chrome://newtab/" });
  committed(blank, "chrome://newtab/");
  takeLiveHideCounts();
  const cancelled = await createFromPrompt(windowId, [null]);
  assert.equal(cancelled.folderId, null);
  assert.equal(cancelled.asked[0].value, "", "a non-web active tab offers nothing");
  const before = Object.keys(S().tabs).length;
  const retried = await createFromPrompt(windowId, ["", "ftp://files.example", "https://me:pw@example.com", "bad..host", null]);
  assert.equal(retried.folderId, null, "giving up after invalid input makes nothing");
  assert.equal(retried.asked.length, 5);
  assert.equal(retried.asked[2].value, "ftp://files.example");
  assert.notEqual(retried.asked[1].message, retried.asked[0].message, "the retry says what's wrong");
  const fixed = await createFromPrompt(windowId, ["nope nope", "Wiki.Example.com/page"]);
  assert.equal(live().folders[fixed.folderId].site, "wiki.example.com");
  assert.equal(takeLiveHideCounts().live_site_tabs_folders_created, 1, "only the folder actually made counts");
  assert.equal(Object.keys(S().tabs).length, before, "no tab opened, moved or closed");
  removeFolder(fixed.folderId);
  S().closeTabs([blank]);
});

test("two site folders in one profile each follow their own site as tabs open, navigate and close across windows", async () => {
  const { windowId, profileId } = await setup();
  const docsFolder = newLiveFolder(windowId, "siteTabs", { site: "docs.example.com" });
  const shopFolder = newLiveFolder(windowId, "siteTabs", { site: "shop.test" });
  const other = S().createWindow({ url: "https://start.example/" });
  const a = openTab(windowId, "https://docs.example.com/home");
  const b = openTab(other, "https://docs.example.com/home");
  const c = openTab(windowId, "https://elsewhere.example/");
  const d = openTab(other, "https://eu.shop.test/cart");
  const docs = () => siteTabIds(S(), profileId, "docs.example.com");
  const shop = () => siteTabIds(S(), profileId, "shop.test");
  assert.deepEqual(new Set(docs()), new Set([a, b]), "same-URL tabs each list");
  assert.deepEqual(shop(), [d]);
  const before = docs();
  S().updateTab(c, { title: "Unrelated" });
  assert.equal(docs(), docs(), "reading twice reuses the list");
  assert.deepEqual(docs(), before, "an unrelated change keeps the same members in order");
  S().navigate(c, "https://shop.test/");
  committed(c, "https://shop.test/");
  assert.ok(shop().includes(c) && !docs().includes(c), "navigating onto a site adds it there only");
  committed(a, "https://example.com/");
  assert.ok(!docs().includes(a), "navigating to the parent domain drops it");
  assert.equal(S().tabs[a].url, "https://example.com/", "the tab itself is left alone");
  S().closeTabs([b]);
  assert.ok(!docs().includes(b), "closing drops it");
  assert.equal(activateSiteTab(d, profileId, "docs.example.com"), false, "a tab of another site isn't opened through this folder");
  const { ok } = socketClient(92);
  const rows = (await ok("live.list", { profile: profileId })).folders.filter((f) => f.kind === "siteTabs");
  assert.deepEqual(rows.map((f) => [f.site, f.items]), [["docs.example.com", 0], ["shop.test", 2]]);
  S().closeTabs([a, c, d]);
  S().closeWindow(other);
  removeFolder(docsFolder);
  removeFolder(shopFolder);
});

test("private windows, Little Ardia, peeks and other profiles stay out", async () => {
  const { windowId, profileId } = await setup();
  const site = "app.example";
  const mine = openTab(windowId, "https://app.example/me");
  const priv = S().createWindow({ kind: "private", url: "https://start.example/" });
  const privTab = openTab(priv, "https://app.example/private");
  const work = S().createWindow({ profileId: "work", url: "https://start.example/" });
  const workTab = openTab(work, "https://app.example/work");
  const ids = siteTabIds(S(), profileId, site);
  assert.ok(ids.includes(mine));
  assert.ok(!ids.includes(privTab), "a private window's tab isn't listed");
  assert.ok(!ids.includes(workTab), "another profile's tab isn't listed");
  assert.deepEqual(siteTabIds(S(), "work", site), [workTab]);
  assert.deepEqual(siteTabIds(S(), S().windows[priv].profileId, site), [], "an incognito profile lists nothing");
  assert.equal(activateSiteTab(workTab, profileId, site), false, "a tab of another profile can't be opened through this profile");
  assert.equal(newLiveFolder(priv, "siteTabs", { site }), null, "a private window can't hold one");
  const little = S().createWindow({ kind: "small", profileId, url: "https://app.example/little" });
  assert.ok(!siteTabIds(S(), profileId, site).includes(S().windows[little].tabIds[0]), "a Little Ardia window's tab isn't listed");
  const source = openTab(windowId, "https://start.example/");
  const peek = S().openPeek(source, "https://app.example/peeked");
  committed(peek, "https://app.example/peeked");
  assert.ok(!siteTabIds(S(), profileId, site).includes(peek), "a peek isn't listed");
  S().closeWindow(little);
  S().closeWindow(priv);
  S().closeWindow(work);
  S().closeTabs([mine, source]);
});

test("activating focuses the window holding the tab, switches to it and reopens nothing", async () => {
  const { windowId, profileId } = await setup();
  const other = S().createWindow({ url: "https://start.example/" });
  const target = openTab(other, "https://intranet.corp.test/target");
  S().setFocusedWindow(windowId);
  const tabCount = Object.keys(S().tabs).length;
  takeLiveHideCounts();
  assert.equal(activateSiteTab(target, profileId, "corp.test"), true);
  assert.equal(activeTabId(S(), other), target);
  assert.equal(focusedWindowOf(S()), other);
  assert.equal(Object.keys(S().tabs).length, tabCount, "no tab opened");
  assert.equal(takeLiveHideCounts().live_site_tabs_activations, 1);
  S().closeTabs([target]);
  assert.equal(activateSiteTab(target, profileId, "corp.test"), false, "a closed tab isn't reopened");
  S().closeWindow(other);
});

test("the socket creates, lists, opens and validates a siteTabs folder", async () => {
  const { windowId, profileId } = await setup();
  const tab = openTab(windowId, "http://localhost:5173/dash");
  const { ok, call } = socketClient(91);
  for (const params of [{ kind: "siteTabs" }, { kind: "siteTabs", site: "ftp://x.test" }, { kind: "siteTabs", site: "a:b@x.test" }, { kind: "siteTabs", site: "" }, { kind: "siteTabs", site: "localhost", sources: ["github"] }]) {
    assert.equal((await call("live.create", { profile: profileId, ...params })).error?.code, "bad_request", JSON.stringify(params));
  }
  for (const [label, site] of Object.entries(URL_SCHEMES)) {
    const rejected = await call("live.create", { profile: profileId, kind: "siteTabs", site });
    assert.equal(rejected.error?.code, "bad_request", label);
  }
  const row = await ok("live.create", { profile: profileId, kind: "siteTabs", site: "http://LocalHost:9000/x" });
  assert.equal(row.kind, "siteTabs");
  assert.equal(row.site, "localhost");
  assert.equal(row.name, "localhost");
  assert.deepEqual(row.sources, []);
  assert.equal(row.items, 1);
  const named = await ok("live.create", { profile: profileId, kind: "siteTabs", site: "127.0.0.1", name: "Local API" });
  assert.equal(named.name, "Local API");
  const page = await ok("live.items", { folder: row.id });
  assert.deepEqual(page.items, [{ tab, window: windowId, title: "Page", url: "http://localhost:5173/dash" }]);
  assert.equal((await call("live.update", { folder: row.id, sources: ["github"] })).error?.code, "bad_request");
  assert.equal((await ok("live.update", { folder: row.id, name: "Dev" })).name, "Dev", "it can be renamed");
  await ok("live.refresh", { folder: row.id });
  assert.equal(live().status[row.id].lastFetch, null);
  const opened = await ok("live.open", { folder: row.id, item: tab });
  assert.deepEqual(opened, { tab, window: windowId });
  assert.equal(activeTabId(S(), windowId), tab);
  assert.equal((await call("live.open", { folder: row.id, item: "tab-missing" })).error?.code, "no_window");
  const workFolder = await ok("live.create", { profile: "work", kind: "siteTabs", site: "localhost" });
  assert.equal((await call("live.open", { folder: workFolder.id, item: tab })).error?.code, "no_window", "another profile's folder can't open this tab");
  await ok("live.remove", { folder: row.id });
  await ok("live.remove", { folder: named.id });
  await ok("live.remove", { folder: workFolder.id });
  assert.ok(S().tabs[tab], "deleting the folder leaves its tabs open");
  S().closeTabs([tab]);
});

test("deleting a site folder from the menu path closes none of the tabs it showed", async () => {
  const { windowId } = await setup();
  const { folderId } = await createFromPrompt(windowId, ["keep.example"]);
  const tab = openTab(windowId, "https://keep.example/stay");
  deleteLiveFolder(folderId);
  assert.ok(S().tabs[tab]);
  assert.ok(!live().folders[folderId]);
  S().closeTabs([tab]);
});

test("a restored site folder with a bad or missing site is kept softly, lists nothing and gets a name", async () => {
  const { windowId, profileId } = await setup();
  const id = newLiveFolder(windowId, "siteTabs", { site: "fine.example" });
  const saved = live().folders[id];
  const { site: _dropped, ...siteless } = saved;
  const restored = restoredFolders({
    broken: { ...saved, id: "broken", site: "javascript:alert(1)", name: "", sources: ["github"] },
    missing: { ...siteless, id: "missing", name: "Mine" },
    wrongType: { ...saved, id: "wrongType", site: 7, name: 3 },
    messy: { ...saved, id: "messy", site: "Fine.Example." },
  });
  assert.equal(restored.broken.site, undefined);
  assert.equal(restored.broken.name, "Site Tabs");
  assert.deepEqual(restored.broken.sources, []);
  assert.equal(restored.missing.site, undefined);
  assert.equal(restored.missing.name, "Mine", "a custom name survives");
  assert.equal(restored.wrongType.site, undefined);
  assert.equal(restored.wrongType.name, "Site Tabs");
  assert.equal(restored.messy.site, "fine.example");
  assert.deepEqual(siteTabIds(S(), profileId, restored.broken.site), []);
  removeFolder(id);
});

test("copies of one shared tab across windows list once, by the copy holding the page", async (t) => {
  const { windowId, profileId } = await setup();
  S().updateSettings({ shareTabsAcrossWindows: true });
  t.after(() => S().updateSettings({ shareTabsAcrossWindows: false }));
  const first = openTab(windowId, "https://board.example/shared");
  const twin = openTab(windowId, "https://board.example/shared");
  const second = S().createWindow({ url: "https://start.example/" });
  const copies = Object.values(S().tabs).filter((tab) => tab.url === "https://board.example/shared" && tab.profileId === profileId);
  assert.ok(copies.length > 2, `the second window holds copies (${copies.length})`);
  const ids = siteTabIds(S(), profileId, "board.example");
  assert.equal(ids.length, 2, "one row per shared tab");
  for (const id of ids) assert.ok(["loaded", "adopted"].includes(S().tabs[id].page.kind), "the listed copy holds the page");
  assert.ok(ids.includes(first) && ids.includes(twin));
  S().closeWindow(second);
});
