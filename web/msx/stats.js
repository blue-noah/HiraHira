// HiraHira's anonymous play statistics (ADR 0034). Written by Zola from site/templates/stats.js.txt
// with the game's own lists (crates/hirahira_game/src/stats.rs): do not edit the copies in web.
//
// One small event when the game's page opens and one per game, every field coarse, with no identifier, no cookie and no storage. The
// page sends nothing when Do Not Track or Global Privacy Control is set, nor anywhere but on the
// published sites.

/// Where the events go: the main site's endpoint, also from the Amiga's and the MSX's sites.
export const ENDPOINT = "https://hirahira.keepcalm.fun/api/stats";
/// The only pages that send: a copy served anywhere else, as in development, stays silent.
export const HOSTS = ["hirahira.keepcalm.fun", "amiga.hirahira.keepcalm.fun", "msx.hirahira.keepcalm.fun"];

export const SCHEMA = 1;
export const VERSION = "0.1.0";
export const UNKNOWN = "unknown";
export const MOST_MINUTES = 600;
export const MOST_SEASONS = 99;
export const MOST_MAJOR = 999;
export const MOST_SIDE = 16384;
export const MOST_RATIO = 10;
export const ARCH_LENGTH = 24;
export const SCORE_BANDS = ["0","1-99","100-999","1000-9999","10000-99999","100000+"];
export const FPS_BANDS = ["<15","15-29","30-49","50-69","70-109","110-149","150+"];
export const SCREEN_BANDS = ["<800","800-1279","1280-1919","1920-2559","2560-3839","3840+"];
export const GPU_VENDORS = ["apple","amd","intel","nvidia","qualcomm","arm","imagination","microsoft","google","mesa","samsung","broadcom","other"];
export const BROWSERS = ["chrome","edge","firefox","safari","opera","samsung","other","none"];
export const SYSTEMS = ["macos","windows","linux","android","ios","chromeos","other"];
export const WEBGPU = ["ok","missing","no-adapter","failed"];
export const FIELDS = ["v","platform","version","minutes","seasons","score","fps","gpu_vendor","gpu_arch","screen","browser","browser_major","os","os_major"];

export const OPENING_FIELDS = ["v","webgpu","screen","pixel_ratio","language","browser","browser_major","os","os_major"];

/// Do Not Track or Global Privacy Control is set: nothing is sent.
export function refused(navigator, window = {}) {
  const dnt = [navigator.doNotTrack, window.doNotTrack, navigator.msDoNotTrack];
  return dnt.some(value => value === "1" || value === "yes") || navigator.globalPrivacyControl === true;
}

/// The major version in a text such as "131.0.6778": 0 if there is none or it is out of range.
export function major(text) {
  const value = Number.parseInt(String(text ?? ""), 10);
  return Number.isInteger(value) && value >= 0 && value <= MOST_MAJOR ? value : 0;
}

/// The band of a screen by its long side, in CSS pixels, as the game makes it.
export function screenBand(width, height) {
  const side = Math.max(Number(width) || 0, Number(height) || 0);
  if (side <= 0) return UNKNOWN;
  const floors = [0, 800, 1280, 1920, 2560, 3840];
  let band = 0;
  floors.forEach((floor, index) => { if (side >= floor) band = index; });
  return SCREEN_BANDS[band];
}

/// The browser's and the system's families with their major versions, from the User-Agent: only
/// these four values leave the page, never the User-Agent itself. Systems that freeze their
/// version in it (Windows, macOS) give 0. From iOS 26 the User-Agent says iOS 18 for ever: there
/// Safari's own version, which is the system's, tells the truth; without it 18 is unknown, 0.
export function family(userAgent) {
  const ua = String(userAgent ?? "");
  const browsers = [
    ["edge", /Edg(?:e|A|iOS)?\/(\d+)/],
    ["opera", /(?:OPR|OPX)\/(\d+)/],
    ["samsung", /SamsungBrowser\/(\d+)/],
    ["firefox", /(?:Firefox|FxiOS)\/(\d+)/],
    ["chrome", /(?:Chrome|CriOS)\/(\d+)/],
    ["safari", /Version\/(\d+)[^ ]* (?:Mobile\/\S+ )?Safari\//],
  ];
  let [browser, browserMajor] = ["other", 0];
  for (const [name, pattern] of browsers) {
    const found = ua.match(pattern);
    if (found) {
      [browser, browserMajor] = [name, major(found[1])];
      break;
    }
  }
  const systems = [
    ["ios", /(?:iPhone|iPad|iPod).*? OS (\d+)_/],
    ["android", /Android (\d+)/],
    ["chromeos", /CrOS/],
    ["windows", /Windows/],
    ["macos", /Mac OS X/],
    ["linux", /Linux/],
  ];
  let [os, osMajor] = ["other", 0];
  for (const [name, pattern] of systems) {
    const found = ua.match(pattern);
    if (found) {
      [os, osMajor] = [name, found[1] ? major(found[1]) : 0];
      break;
    }
  }
  if (os === "ios") {
    const safari = major(ua.match(/Version\/(\d+)/)?.[1]);
    osMajor = safari || (osMajor === 18 ? 0 : osMajor);
  }
  return { browser, browser_major: browserMajor, os, os_major: osMajor };
}

/// The GPU's vendor and architecture from WebGPU's adapter.info: never its description or device.
export function gpu(info) {
  const vendor = String(info?.vendor ?? "").trim().toLowerCase();
  const arch = String(info?.architecture ?? "").trim().toLowerCase();
  const pattern = new RegExp(`^[a-z0-9][a-z0-9-]{0,${ARCH_LENGTH - 1}}$`);
  return {
    gpu_vendor: vendor === "" ? "" : GPU_VENDORS.includes(vendor) ? vendor : "other",
    gpu_arch: pattern.test(arch) ? arch : "",
  };
}

/// What the page knows of where the game is played: browser, system, screen and GPU.
export function host(navigator, screen, gpuInfo) {
  return { ...gpu(gpuInfo), screen: screenBand(screen?.width, screen?.height), ...family(navigator.userAgent) };
}

/// The whole event, with the fields of FIELDS in their order and nothing else.
export function event(platform, play, where) {
  const whole = {
    v: SCHEMA,
    platform,
    version: String(play.version ?? VERSION),
    minutes: Math.min(Math.max(Math.round(Number(play.minutes) || 0), 0), MOST_MINUTES),
    seasons: Math.min(Math.max(Math.round(Number(play.seasons) || 0), 0), MOST_SEASONS),
    score: SCORE_BANDS.includes(play.score) ? play.score : UNKNOWN,
    fps: FPS_BANDS.includes(play.fps) ? play.fps : UNKNOWN,
    ...where,
  };
  return Object.fromEntries(FIELDS.map(key => [key, whole[key]]));
}

/// Sends an event as plain text, which needs no preflight even from the other two sites: the browser
/// sends it even while the page closes.
export function send(navigator, location, value) {
  if (!HOSTS.includes(location?.hostname)) return false;
  return navigator.sendBeacon(ENDPOINT, JSON.stringify(value));
}

/// The screen's size in CSS pixels, the long side first, so that turning a phone changes nothing.
export function screenSize(screen) {
  const sides = [screen?.width, screen?.height].map(side => Math.round(Number(side) || 0));
  if (sides.some(side => side < 1 || side > MOST_SIDE)) return UNKNOWN;
  return `${Math.max(...sides)}x${Math.min(...sides)}`;
}

/// The device's pixels for a CSS pixel, to a tenth: 0 if it is unknown.
export function pixelRatio(value) {
  const ratio = Math.round((Number(value) || 0) * 10) / 10;
  return ratio > 0 && ratio <= MOST_RATIO ? ratio : 0;
}

/// The language of a tag such as "it-IT", without the country: empty if it is unknown.
export function language(tag) {
  return String(tag ?? "").toLowerCase().match(/^([a-z]{2,3})(?:-|$)/)?.[1] ?? "";
}

/// The game's page opens: one event says whether the browser has the WebGPU the game needs, one of
/// WEBGPU, so that the browsers that cannot play are counted too (ADR 0043).
export function reportOpening(page, webgpu) {
  if (refused(page.navigator, page)) return false;
  const whole = {
    v: SCHEMA,
    webgpu,
    screen: screenSize(page.screen),
    pixel_ratio: pixelRatio(page.devicePixelRatio),
    language: language(page.navigator.language),
    ...family(page.navigator.userAgent),
  };
  return send(page.navigator, page.location, Object.fromEntries(OPENING_FIELDS.map(key => [key, whole[key]])));
}

/// The browser game: the game says where it is with `hirahira-play` events, and the page sends the
/// last one once per game, when the game ends or the page is hidden.
export function watchGames(page, gpuInfo) {
  if (refused(page.navigator, page)) return false;
  const where = host(page.navigator, page.screen, gpuInfo);
  const sent = new Set();
  let latest = null;
  const flush = () => {
    if (latest && !sent.has(latest.game)) {
      sent.add(latest.game);
      send(page.navigator, page.location, event("web", latest, where));
    }
  };
  page.addEventListener("hirahira-play", ({ detail }) => {
    let play;
    try {
      play = JSON.parse(detail);
    } catch {
      return;
    }
    if (!play || sent.has(play.game)) return;
    latest = play;
    if (play.end) flush();
  });
  page.document.addEventListener("visibilitychange", () => {
    if (page.document.visibilityState === "hidden") flush();
  });
  page.addEventListener("pagehide", flush);
  return true;
}

/// The Amiga's and the MSX's pages: the page cannot see the game inside the emulator, so only the time
/// the page was looked at is sent, when it is hidden or closed. Who comes back to it and stays sends the
/// minutes since the last note, marked as `more`: with the first note alone counted as a visit, the
/// minutes add up, and nothing says which visit they are of (issue #243). A page opened in the
/// background counts from when it is seen, and if it never is, it sends nothing.
export function watchPage(page, platform, now = () => page.performance.now()) {
  if (refused(page.navigator, page)) return false;
  const where = host(page.navigator, page.screen, null);
  const hidden = () => page.document.visibilityState === "hidden";
  let start = hidden() ? null : now();
  let unsent = 0;
  let visited = false;
  const flush = () => {
    if (start === null) return;
    unsent += now() - start;
    start = null;
    const minutes = Math.round(unsent / 60000);
    if (visited && minutes === 0) return;
    unsent -= minutes * 60000;
    const note = event(platform, { minutes, seasons: 0 }, where);
    send(page.navigator, page.location, visited ? { ...note, more: true } : note);
    visited = true;
  };
  // "pageshow" comes at the first opening too, in the background as well.
  const back = () => {
    if (!hidden()) start ??= now();
  };
  page.document.addEventListener("visibilitychange", () => {
    if (hidden()) flush();
    else back();
  });
  page.addEventListener("pageshow", back);
  page.addEventListener("pagehide", flush);
  return true;
}
