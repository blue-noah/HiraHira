// The tests of the pages' statistics script (web/site/stats.js, written by scripts/site.sh,
// ADR 0034): the coarse values, Do Not Track and Global Privacy Control, the schema the endpoint
// accepts, and one event per game. Usage: node --test web/stats/*.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";

import { load } from "./load.mjs";

const client = await load("site/stats.js");
const endpoint = await load("cloudflare/functions/api/stats.js");

const UA = {
  chromeMac: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
  edgeWindows: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.2903.70",
  firefoxLinux: "Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0",
  safariMac: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
  safariIphone: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.2 Mobile/15E148 Safari/604.1",
  safariIphone26: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Mobile/15E148 Safari/604.1",
  firefoxIphone: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) FxiOS/162.0 Mobile/15E148 Safari/605.1.15",
  chromeAndroid: "Mozilla/5.0 (Linux; Android 15; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
  samsung: "Mozilla/5.0 (Linux; Android 14; SM-S918B) AppleWebKit/537.36 (KHTML, like Gecko) SamsungBrowser/27.0 Chrome/125.0.0.0 Mobile Safari/537.36",
  opera: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36 OPR/115.0.0.0",
  chromeOs: "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
  firefoxIpad: "Mozilla/5.0 (iPad; CPU OS 17_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) FxiOS/133.0 Mobile/15E148 Safari/605.1.15",
};

test("Do Not Track and Global Privacy Control are respected, in all their spellings", () => {
  assert.equal(client.refused({}), false);
  assert.equal(client.refused({ doNotTrack: "0", globalPrivacyControl: false }), false);
  assert.equal(client.refused({ doNotTrack: "unspecified" }), false);
  assert.equal(client.refused({ doNotTrack: "1" }), true);
  assert.equal(client.refused({ msDoNotTrack: "1" }), true);
  assert.equal(client.refused({ doNotTrack: "yes" }), true, "old Firefox");
  assert.equal(client.refused({}, { doNotTrack: "1" }), true, "old Safari and Edge");
  assert.equal(client.refused({ globalPrivacyControl: true }), true);
});

test("browser and system are families with their major version, never the User-Agent", () => {
  const families = Object.fromEntries(Object.entries(UA).map(([name, ua]) => [name, client.family(ua)]));
  const pick = ({ browser, browser_major, os, os_major }) => [browser, browser_major, os, os_major];
  assert.deepEqual(pick(families.chromeMac), ["chrome", 131, "macos", 0], "macOS freezes its version");
  assert.deepEqual(pick(families.edgeWindows), ["edge", 131, "windows", 0]);
  assert.deepEqual(pick(families.firefoxLinux), ["firefox", 133, "linux", 0]);
  assert.deepEqual(pick(families.safariMac), ["safari", 26, "macos", 0]);
  assert.deepEqual(pick(families.safariIphone), ["safari", 18, "ios", 18]);
  assert.deepEqual(pick(families.safariIphone26), ["safari", 26, "ios", 26], "iOS 26 and later still say 18");
  assert.deepEqual(pick(families.firefoxIphone), ["firefox", 162, "ios", 0], "18 alone may be any later one");
  assert.deepEqual(pick(families.chromeAndroid), ["chrome", 131, "android", 15]);
  assert.deepEqual(pick(families.samsung), ["samsung", 27, "android", 14]);
  assert.deepEqual(pick(families.opera), ["opera", 115, "windows", 0]);
  assert.deepEqual(pick(families.chromeOs), ["chrome", 131, "chromeos", 0]);
  assert.deepEqual(pick(families.firefoxIpad), ["firefox", 133, "ios", 17]);
  assert.deepEqual(pick(client.family("")), ["other", 0, "other", 0]);
  assert.deepEqual(pick(client.family(undefined)), ["other", 0, "other", 0]);
  assert.deepEqual(Object.keys(families.chromeMac), ["browser", "browser_major", "os", "os_major"]);
  assert.equal(client.major("1000"), 0, "beyond any real version");
  assert.equal(client.major("x"), 0);
});

test("the GPU keeps its vendor from the list and a plain architecture, never its description", () => {
  assert.deepEqual(client.gpu({ vendor: "apple", architecture: "metal-3", description: "Apple M2 Pro" }), {
    gpu_vendor: "apple",
    gpu_arch: "metal-3",
  });
  assert.deepEqual(client.gpu({ vendor: "NVIDIA", architecture: "Turing" }), { gpu_vendor: "nvidia", gpu_arch: "turing" });
  assert.deepEqual(client.gpu({ vendor: "acme", architecture: "Some GPU (rev 2)" }), { gpu_vendor: "other", gpu_arch: "" });
  assert.deepEqual(client.gpu({ vendor: "", architecture: "x".repeat(25) }), { gpu_vendor: "", gpu_arch: "" });
  assert.deepEqual(client.gpu(null), { gpu_vendor: "", gpu_arch: "" });
});

test("the screen falls in the same bands as in the game", () => {
  const bands = [[0, 0], [390, 844], [360, 640], [1440, 900], [1920, 1080], [2560, 1440], [5120, 2880]]
    .map(([width, height]) => client.screenBand(width, height));
  assert.deepEqual(bands, ["unknown", "800-1279", "<800", "1280-1919", "1920-2559", "2560-3839", "3840+"]);
  assert.equal(client.screenBand(undefined, "x"), "unknown");
});

test("the event has the schema's fields in order, and the endpoint accepts it", () => {
  const where = client.host({ userAgent: UA.firefoxLinux }, { width: 1920, height: 1080 }, { vendor: "amd", architecture: "rdna-3" });
  const play = { version: "0.1.0", minutes: 4, seasons: 2, score: "100-999", fps: "50-69", game: 1, end: true };
  const event = client.event("web", play, where);
  assert.deepEqual(Object.keys(event), client.FIELDS);
  assert.deepEqual(client.FIELDS, endpoint.FIELDS);
  assert.deepEqual(event, {
    v: 1,
    platform: "web",
    version: "0.1.0",
    minutes: 4,
    seasons: 2,
    score: "100-999",
    fps: "50-69",
    gpu_vendor: "amd",
    gpu_arch: "rdna-3",
    screen: "1920-2559",
    browser: "firefox",
    browser_major: 133,
    os: "linux",
    os_major: 0,
  });
  assert.notEqual(endpoint.validate(JSON.stringify(event)), null);
  // Odd values from the page are brought back inside the schema.
  const odd = client.event("amiga-web", { minutes: 9999, seasons: -3, score: "lots", fps: 60 }, client.host({}, {}, null));
  assert.deepEqual([odd.minutes, odd.seasons, odd.score, odd.fps, odd.version], [600, 0, "unknown", "unknown", client.VERSION]);
  assert.notEqual(endpoint.validate(JSON.stringify(odd)), null);
});

test("the lists of the page are the endpoint's", () => {
  for (const name of ["SCORE_BANDS", "FPS_BANDS", "SCREEN_BANDS", "GPU_VENDORS", "BROWSERS", "SYSTEMS", "WEBGPU", "FIELDS", "OPENING_FIELDS"]) {
    assert.deepEqual(client[name], endpoint[name], name);
  }
  for (const name of ["SCHEMA", "MOST_MINUTES", "MOST_SEASONS", "MOST_MAJOR", "UNKNOWN"]) {
    assert.equal(client[name], endpoint[name], name);
  }
});

/// A page with what the script uses, which records the beacons it sends.
function page({ hostname = "hirahira.keepcalm.fun", navigator = {}, visibilityState = "visible" } = {}) {
  const listeners = {};
  const documentListeners = {};
  const beacons = [];
  let clock = 0;
  const fake = {
    navigator: { userAgent: UA.chromeMac, sendBeacon: (url, body) => beacons.push({ url, body: JSON.parse(body) }) || true, ...navigator },
    screen: { width: 1512, height: 982 },
    devicePixelRatio: 2,
    location: { hostname },
    performance: { now: () => clock },
    document: {
      visibilityState,
      addEventListener: (type, listener) => { documentListeners[type] = listener; },
    },
    addEventListener: (type, listener) => { listeners[type] = listener; },
    play: detail => listeners["hirahira-play"]?.({ detail: JSON.stringify(detail) }),
    hide: () => {
      fake.document.visibilityState = "hidden";
      documentListeners.visibilitychange?.();
    },
    show: () => {
      fake.document.visibilityState = "visible";
      documentListeners.visibilitychange?.();
    },
    leave: () => listeners.pagehide?.(),
    tick: milliseconds => { clock += milliseconds; },
    beacons,
    listeners,
  };
  return fake;
}

const progress = (game, minutes, end = false) => ({ version: "0.1.0", minutes, seasons: 1, score: "0", fps: "50-69", game, end });

test("the browser game sends one event per game: at its end, or when the page is hidden", () => {
  const tab = page();
  assert.equal(client.watchGames(tab, { vendor: "apple", architecture: "metal-3" }), true);
  tab.play(progress(1, 0));
  tab.play(progress(1, 2));
  assert.equal(tab.beacons.length, 0, "nothing while the game goes on");
  tab.play(progress(1, 3, true));
  assert.equal(tab.beacons.length, 1, "the end of the game is sent at once");
  assert.equal(tab.beacons[0].url, "https://hirahira.keepcalm.fun/api/stats");
  assert.deepEqual([tab.beacons[0].body.minutes, tab.beacons[0].body.gpu_arch, tab.beacons[0].body.platform], [3, "metal-3", "web"]);
  assert.ok(!("game" in tab.beacons[0].body) && !("end" in tab.beacons[0].body), "the game's number stays in the page");
  tab.play(progress(1, 4, true));
  assert.equal(tab.beacons.length, 1, "a game is sent once");
  tab.play(progress(2, 1));
  tab.hide();
  tab.leave();
  assert.equal(tab.beacons.length, 2, "the second game when the page is hidden, once");
  assert.equal(tab.beacons[1].body.minutes, 1);
  tab.listeners["hirahira-play"]({ detail: "not json" });
  tab.listeners["hirahira-play"]({ detail: "null" });
  tab.leave();
  assert.equal(tab.beacons.length, 2, "nothing new to send");
});

test("the page says once, when it opens, whether the browser has WebGPU", () => {
  for (const webgpu of client.WEBGPU) {
    const tab = page({ navigator: { userAgent: UA.safariIphone, language: "it-IT" } });
    assert.ok(client.reportOpening(tab, webgpu));
    tab.leave();
    assert.equal(tab.beacons.length, 1);
    const event = tab.beacons[0].body;
    assert.deepEqual(event, { v: 1, webgpu, screen: "1512x982", pixel_ratio: 2, language: "it", browser: "safari", browser_major: 18, os: "ios", os_major: 18 });
    assert.deepEqual(Object.keys(event), client.OPENING_FIELDS);
    assert.notEqual(endpoint.validate(JSON.stringify(event)), null);
  }
});

test("the screen's size, its pixel ratio and the language stay inside the schema", () => {
  assert.equal(client.screenSize({ width: 393, height: 852 }), "852x393", "the same however the phone is held");
  for (const odd of [undefined, {}, { width: 0, height: 9 }, { width: 99999, height: 9 }]) assert.equal(client.screenSize(odd), "unknown");
  assert.deepEqual([2, 2.625, 1.100000023841858, undefined, -1, 99].map(client.pixelRatio), [2, 2.6, 1.1, 0, 0, 0]);
  assert.deepEqual(["it-IT", "en", "zh-Hant-TW", "fil", "", undefined, "x-odd", "english"].map(client.language), ["it", "en", "zh", "fil", "", "", "", ""]);
});

test("with Do Not Track or Global Privacy Control the page sends nothing and listens to nothing", () => {
  for (const navigator of [{ doNotTrack: "1" }, { globalPrivacyControl: true }]) {
    const tab = page({ navigator });
    assert.equal(client.watchGames(tab, null), false);
    assert.equal(client.reportOpening(tab, "ok"), false);
    assert.equal(tab.beacons.length, 0);
    assert.equal(client.watchPage(tab, "amiga-web"), false);
    assert.deepEqual(Object.keys(tab.listeners), []);
  }
});

test("a copy of the page served elsewhere, as in development, sends nothing", () => {
  const tab = page({ hostname: "127.0.0.1" });
  client.watchGames(tab, null);
  client.reportOpening(tab, "ok");
  tab.play(progress(1, 5, true));
  assert.equal(tab.beacons.length, 0);
});

for (const [site, platform] of [["amiga", "amiga-web"], ["msx", "msx-web"]]) test(`the ${site} page sends how long it was looked at, once a visit`, () => {
  const hostname = `${site}.hirahira.keepcalm.fun`;
  const tab = page({ hostname });
  assert.equal(client.watchPage(tab, platform), true);
  tab.tick(7.6 * 60000);
  tab.hide();
  tab.leave();
  assert.equal(tab.beacons.length, 1);
  const event = tab.beacons[0].body;
  assert.deepEqual([event.platform, event.minutes, event.seasons, event.score, event.gpu_vendor], [platform, 8, 0, "unknown", ""]);
  assert.notEqual(endpoint.validate(JSON.stringify(event)), null);
  const left = page({ hostname });
  client.watchPage(left, platform);
  left.document.visibilityState = "visible";
  left.leave();
  assert.equal(left.beacons.length, 1, "closing without hiding first sends too");

  // Who comes back is not a new visit: only the minutes since then, without those spent elsewhere.
  tab.tick(30 * 60000);
  tab.show();
  tab.tick(12.2 * 60000);
  tab.hide();
  tab.leave();
  assert.equal(tab.beacons.length, 2);
  const more = tab.beacons[1].body;
  assert.deepEqual([more.platform, more.minutes, more.more], [platform, 12, true]);
  assert.notEqual(endpoint.validate(JSON.stringify(more)), null);
  assert.equal(event.more, undefined);
  // A glance sends nothing, but its seconds are kept: 7.6 + 12.2 + 0.3 + 0.7 minutes are 21 in all.
  for (const [minutes, notes] of [[0.3, 2], [0.7, 3]]) {
    tab.show();
    tab.tick(minutes * 60000);
    tab.hide();
    assert.equal(tab.beacons.length, notes);
  }
  assert.equal(tab.beacons.reduce((sum, { body }) => sum + body.minutes, 0), 21);
});

test("an emulator's page opened in the background counts no time until it is seen", () => {
  const tab = page({ hostname: "amiga.hirahira.keepcalm.fun", visibilityState: "hidden" });
  assert.equal(client.watchPage(tab, "amiga-web"), true);
  tab.listeners.pageshow();
  tab.tick(90 * 60000);
  tab.leave();
  assert.equal(tab.beacons.length, 0, "never seen, it was not a visit");
  tab.show();
  tab.tick(3 * 60000);
  tab.hide();
  tab.leave();
  assert.deepEqual(tab.beacons.map(({ body }) => [body.minutes, body.more]), [[3, undefined]]);
});
