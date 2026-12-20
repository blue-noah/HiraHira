// POST /api/stats: HiraHira's anonymous play statistics (ADR 0034), a Pages Function of the
// hirahira project. It accepts one small event with a fixed set of coarse fields, and nothing else,
// and writes it to Workers Analytics Engine through the STATS binding (web/cloudflare/wrangler.toml).
//
// It never reads, nor stores, the IP address, the User-Agent, cookies or anything that could tell
// one player from another: only the event's own fields are written. A request with Do Not Track
// or Global Privacy Control is answered as if it had been written, and is not.
//
// The lists below are the game's (crates/hirahira_game/src/stats.rs): the site generator's tests
// check that they are the same, written the same way.

export const SCHEMA = 1;
export const MOST_BYTES = 1024;
export const MOST_MINUTES = 600;
export const MOST_SEASONS = 99;
export const MOST_MAJOR = 999;
export const UNKNOWN = "unknown";
export const PLATFORMS = ["web","desktop","amiga-web"];
export const SCORE_BANDS = ["0","1-99","100-999","1000-9999","10000-99999","100000+"];
export const FPS_BANDS = ["<15","15-29","30-49","50-69","70-109","110-149","150+"];
export const SCREEN_BANDS = ["<800","800-1279","1280-1919","1920-2559","2560-3839","3840+"];
export const GPU_VENDORS = ["apple","amd","intel","nvidia","qualcomm","arm","imagination","microsoft","google","mesa","samsung","broadcom","other"];
export const BROWSERS = ["chrome","edge","firefox","safari","opera","samsung","other","none"];
export const SYSTEMS = ["macos","windows","linux","android","ios","chromeos","other"];
export const FIELDS = ["v","platform","version","minutes","seasons","score","fps","gpu_vendor","gpu_arch","screen","browser","browser_major","os","os_major"];
/// The pages that may send: the two sites. The desktop app sends no Origin at all.
export const ORIGINS = ["https://hirahira.keepcalm.fun", "https://amiga.hirahira.keepcalm.fun"];

const oneOf = list => value => list.includes(value);
const whole = (low, high) => value => Number.isInteger(value) && value >= low && value <= high;
const matches = pattern => value => typeof value === "string" && pattern.test(value);

/// Every field and what it may be: anything else is refused.
const RULES = {
  v: value => value === SCHEMA,
  platform: oneOf(PLATFORMS),
  version: matches(/^\d{1,3}\.\d{1,3}\.\d{1,3}$/),
  minutes: whole(0, MOST_MINUTES),
  seasons: whole(0, MOST_SEASONS),
  score: oneOf([...SCORE_BANDS, UNKNOWN]),
  fps: oneOf([...FPS_BANDS, UNKNOWN]),
  gpu_vendor: oneOf(["", ...GPU_VENDORS]),
  gpu_arch: matches(/^(?:[a-z0-9][a-z0-9-]{0,23})?$/),
  screen: oneOf([...SCREEN_BANDS, UNKNOWN]),
  browser: oneOf(BROWSERS),
  browser_major: whole(0, MOST_MAJOR),
  os: oneOf(SYSTEMS),
  os_major: whole(0, MOST_MAJOR),
};

/// The event in `text`, if it is exactly one of the schema; otherwise null.
export function validate(text) {
  if (typeof text !== "string" || text.length > MOST_BYTES) return null;
  let value;
  try {
    value = JSON.parse(text);
  } catch {
    return null;
  }
  if (value === null || typeof value !== "object" || Array.isArray(value)) return null;
  const keys = Object.keys(value);
  if (keys.length !== FIELDS.length || !FIELDS.every(key => Object.hasOwn(value, key))) return null;
  return FIELDS.every(key => RULES[key](value[key])) ? value : null;
}

/// The data point for Analytics Engine: the platform as the index, the texts as blob1 to blob9,
/// the numbers as double1 to double5. scripts/stats-query.sh reads them in this order.
export function dataPoint(event) {
  return {
    indexes: [event.platform],
    blobs: [
      event.platform,
      event.version,
      event.score,
      event.fps,
      event.gpu_vendor,
      event.gpu_arch,
      event.screen,
      event.browser,
      event.os,
    ],
    doubles: [event.minutes, event.seasons, event.browser_major, event.os_major, event.v],
  };
}

/// Do Not Track or Global Privacy Control is set on the request.
export function refused(headers) {
  return headers.get("DNT") === "1" || headers.get("Sec-GPC") === "1";
}

const answer = status => new Response(null, { status, headers: { "Cache-Control": "no-store" } });

/// The endpoint itself: 204 when the event is written, or refused by Do Not Track or Global
/// Privacy Control; an error status, without a body, otherwise. One handler for every method, so
/// that only POST goes on.
export async function onRequest({ request, env }) {
  if (request.method !== "POST") {
    return new Response(null, { status: 405, headers: { Allow: "POST", "Cache-Control": "no-store" } });
  }
  const origin = request.headers.get("Origin");
  if (origin !== null && !ORIGINS.includes(origin)) return answer(403);
  const type = (request.headers.get("Content-Type") ?? "").split(";")[0].trim().toLowerCase();
  if (type !== "text/plain" && type !== "application/json") return answer(415);
  const length = Number(request.headers.get("Content-Length") ?? 0);
  if (!(length <= MOST_BYTES)) return answer(413);
  const text = await request.text();
  if (text.length > MOST_BYTES) return answer(413);
  if (refused(request.headers)) return answer(204);
  const event = validate(text);
  if (event === null) return answer(400);
  if (!env.STATS) return answer(503);
  env.STATS.writeDataPoint(dataPoint(event));
  return answer(204);
}
