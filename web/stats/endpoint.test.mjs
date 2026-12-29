// The tests of the statistics endpoint (web/cloudflare/functions/api/stats.js, ADR 0034), with a
// mock of the Analytics Engine binding. Usage: node --test web/stats/*.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";

import { DESKTOP, load } from "./load.mjs";

const endpoint = await load("cloudflare/functions/api/stats.js");

/// A binding that remembers what it is asked to write.
function binding() {
  const written = [];
  return { written, writeDataPoint: point => written.push(point) };
}

/// A request to the endpoint, by default a beacon from the main site.
function request(body, headers = {}, method = "POST") {
  const init = {
    method,
    headers: { "Content-Type": "text/plain;charset=UTF-8", Origin: "https://hirahira.keepcalm.fun", ...headers },
  };
  if (method === "POST") init.body = body;
  return new Request("https://hirahira.keepcalm.fun/api/stats", init);
}

async function post(body, headers, env = { STATS: binding() }) {
  const response = await endpoint.onRequest({ request: request(body, headers), env });
  return { status: response.status, written: env.STATS?.written ?? [], response };
}

test("a valid event is written and answered with 204 and no body", async () => {
  const { status, written, response } = await post(DESKTOP);
  assert.equal(status, 204);
  assert.equal(await response.text(), "");
  assert.equal(response.headers.get("Cache-Control"), "no-store");
  assert.deepEqual(written, [
    {
      indexes: ["desktop"],
      blobs: ["desktop", "0.1.0", "1000-9999", "50-69", "apple", "m2", "1280-1919", "none", "macos"],
      doubles: [13, 3, 0, 15, 1, 0],
    },
  ]);
});

test("the emulators' pages may send more minutes of a visit, the others not", async () => {
  const event = { ...JSON.parse(DESKTOP), platform: "amiga-web" };
  const { status, written } = await post(JSON.stringify({ ...event, more: true }));
  assert.equal(status, 204);
  assert.equal(written[0].doubles[5], 1);
  assert.equal((await post(JSON.stringify(event))).written[0].doubles[5], 0);
  for (const wrong of [{ more: false }, { more: 1 }, { more: true, platform: "web" }, { more: true, platform: "desktop" }]) {
    assert.equal((await post(JSON.stringify({ ...event, ...wrong }))).status, 400);
  }
});

const OPENING = { v: 1, webgpu: "missing", screen: "852x393", pixel_ratio: 3, language: "it", browser: "safari", browser_major: 18, os: "ios", os_major: 18 };

test("a page opened goes to its own dataset, with nothing but its fields", async () => {
  const env = { STATS: binding(), OPENINGS: binding() };
  assert.equal((await post(JSON.stringify(OPENING), {}, env)).status, 204);
  assert.equal(env.STATS.written.length, 0);
  assert.deepEqual(env.OPENINGS.written, [
    { indexes: ["missing"], blobs: ["missing", "852x393", "safari", "ios", "it"], doubles: [18, 18, 1, 3] },
  ]);
  assert.equal((await post(JSON.stringify(OPENING), { DNT: "1" }, env)).status, 204);
  assert.equal(env.OPENINGS.written.length, 1, "nothing with Do Not Track");
  assert.equal((await post(JSON.stringify(OPENING))).status, 503, "without its binding");
  const { screen, ...short } = OPENING;
  const odd = { ...OPENING, screen: "unknown", pixel_ratio: 0, language: "" };
  assert.notEqual(endpoint.validate(JSON.stringify(odd)), null, "the unknown values");
  const wrong = [["screen", "800-1279"], ["screen", "393x852"], ["screen", "99999x9"], ["screen", 852], ["pixel_ratio", 11],
    ["pixel_ratio", "2"], ["language", "it-IT"], ["language", null]].map(([key, value]) => ({ ...OPENING, [key]: value }));
  for (const bad of [...wrong, { ...OPENING, webgpu: "yes" }, { ...OPENING, ip: "203.0.113.7" }, short, { ...JSON.parse(DESKTOP), webgpu: "ok" }]) {
    assert.equal((await post(JSON.stringify(bad), {}, env)).status, 400, JSON.stringify(bad));
  }
  assert.equal(env.OPENINGS.written.length, 1);
});

test("the desktop app, without an Origin, and the Amiga and MSX sites may send; other sites may not", async () => {
  const noOrigin = new Request("https://hirahira.keepcalm.fun/api/stats", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: DESKTOP,
  });
  const env = { STATS: binding() };
  assert.equal((await endpoint.onRequest({ request: noOrigin, env })).status, 204);
  assert.equal(env.STATS.written.length, 1);
  for (const site of ["amiga", "msx"]) {
    assert.equal((await post(DESKTOP, { Origin: `https://${site}.hirahira.keepcalm.fun` })).status, 204, site);
  }
  const elsewhere = await post(DESKTOP, { Origin: "https://example.com" });
  assert.deepEqual([elsewhere.status, elsewhere.written.length], [403, 0]);
});

test("only POST is answered", async () => {
  for (const method of ["GET", "PUT", "DELETE", "OPTIONS"]) {
    const response = await endpoint.onRequest({ request: request(null, {}, method), env: { STATS: binding() } });
    assert.equal(response.status, 405, method);
    assert.equal(response.headers.get("Allow"), "POST");
  }
});

test("Do Not Track and Global Privacy Control are answered as written, and nothing is written", async () => {
  for (const header of [{ DNT: "1" }, { "Sec-GPC": "1" }]) {
    const { status, written } = await post(DESKTOP, header);
    assert.deepEqual([status, written.length], [204, 0], JSON.stringify(header));
  }
  assert.equal((await post(DESKTOP, { DNT: "0" })).written.length, 1, "DNT: 0 asks for nothing");
});

test("other content types and large bodies are refused", async () => {
  assert.equal((await post(DESKTOP, { "Content-Type": "application/x-www-form-urlencoded" })).status, 415);
  assert.equal((await post(DESKTOP, { "Content-Type": "" })).status, 415);
  const large = JSON.stringify({ ...JSON.parse(DESKTOP), pad: "x".repeat(2000) });
  assert.equal((await post(large)).status, 413);
  assert.equal((await post(DESKTOP, { "Content-Length": "5000" })).status, 413);
  assert.equal((await post(DESKTOP, { "Content-Length": "lots" })).status, 413);
});

test("a body over the limit is not read to its end, whatever its length says", async () => {
  // 64 bytes at a time, without an end and without a Content-Length.
  let [read, cancelled] = [0, false];
  const endless = new ReadableStream({
    pull(controller) {
      read += 64;
      if (read > 100 * endpoint.MOST_BYTES) controller.error(new Error("read to the end"));
      else controller.enqueue(new Uint8Array(64).fill(120));
    },
    cancel() { cancelled = true; },
  }, { highWaterMark: 0 });
  const send = body => {
    const whole = new Request("https://hirahira.keepcalm.fun/api/stats", { method: "POST", headers: { "Content-Type": "text/plain" }, body, duplex: "half" });
    const env = { STATS: binding() };
    return endpoint.onRequest({ request: whole, env }).then(({ status }) => [status, env.STATS.written.length]);
  };
  assert.deepEqual(await send(endless), [413, 0]);
  assert.ok(read <= endpoint.MOST_BYTES + 256, `${read} bytes read`);
  assert.ok(cancelled);
  // The limit itself still passes, in pieces that cut a character, and counts bytes, not characters.
  const pieces = text => new ReadableStream({
    start(controller) {
      const bytes = new TextEncoder().encode(text);
      for (let at = 0; at < bytes.length; at += 7) controller.enqueue(bytes.slice(at, at + 7));
      controller.close();
    },
  });
  assert.deepEqual(await send(pieces(DESKTOP.padEnd(endpoint.MOST_BYTES))), [204, 1]);
  assert.deepEqual(await send(pieces(DESKTOP.padEnd(endpoint.MOST_BYTES + 1))), [413, 0]);
  assert.deepEqual(await send(pieces("é".repeat(endpoint.MOST_BYTES / 2))), [400, 0], "read whole");
  assert.deepEqual(await send(pieces("é".repeat(endpoint.MOST_BYTES / 2 + 1))), [413, 0]);
});

test("anything but the exact schema is refused with 400, and nothing is written", async () => {
  const event = JSON.parse(DESKTOP);
  const changed = (key, value) => JSON.stringify({ ...event, [key]: value });
  const without = key => JSON.stringify(Object.fromEntries(Object.entries(event).filter(([other]) => other !== key)));
  const bad = [
    "",
    "not json",
    "[]",
    "null",
    "42",
    JSON.stringify({ ...event, ip: "203.0.113.7" }),
    JSON.stringify({ ...event, user_agent: "Mozilla/5.0" }),
    ...endpoint.FIELDS.map(without),
    changed("v", 2),
    changed("platform", "amiga"),
    changed("version", "1.2"),
    changed("version", "1.2.3-beta"),
    changed("minutes", -1),
    changed("minutes", 601),
    changed("minutes", 1.5),
    changed("minutes", "3"),
    changed("seasons", 100),
    changed("score", "1234"),
    changed("fps", "60"),
    changed("gpu_vendor", "Apple"),
    changed("gpu_vendor", "acme"),
    changed("gpu_arch", "Apple M2 Pro"),
    changed("gpu_arch", "a".repeat(25)),
    changed("gpu_arch", "-m2"),
    changed("screen", "1512x982"),
    changed("browser", "netscape"),
    changed("browser_major", 1000),
    changed("os", "beos"),
    changed("os_major", null),
  ];
  for (const body of bad) {
    const { status, written } = await post(body);
    assert.deepEqual([status, written.length], [400, 0], body);
  }
});

test("the unknown values, empty GPU fields and the edges of the ranges are accepted", () => {
  const event = JSON.parse(DESKTOP);
  const good = [
    { ...event, platform: "amiga-web", seasons: 0, score: "unknown", fps: "unknown", gpu_vendor: "", gpu_arch: "" },
    { ...event, platform: "msx-web", seasons: 0, score: "unknown", fps: "unknown", gpu_vendor: "", gpu_arch: "" },
    { ...event, platform: "web", minutes: 0, screen: "unknown", browser: "firefox", browser_major: 999 },
    { ...event, minutes: 600, seasons: 99, gpu_arch: "a".repeat(24), os_major: 0 },
  ];
  for (const value of good) assert.notEqual(endpoint.validate(JSON.stringify(value)), null, JSON.stringify(value));
  assert.equal(endpoint.validate(42), null, "only text");
});

test("without the binding the endpoint says so, after checking the event", async () => {
  assert.equal((await post(DESKTOP, {}, {})).status, 503);
  assert.equal((await post("{}", {}, {})).status, 400);
});

test("nothing of the request but the event's fields reaches the data point", async () => {
  const headers = { "CF-Connecting-IP": "203.0.113.7", "User-Agent": "Mozilla/5.0 (Secret) Firefox/133.0", Cookie: "id=42" };
  const { written } = await post(DESKTOP, headers);
  const stored = JSON.stringify(written);
  for (const value of ["203.0.113.7", "Mozilla", "Secret", "id=42"]) assert.ok(!stored.includes(value), value);
});

test("the lists are those of the game", () => {
  assert.deepEqual(endpoint.FIELDS, Object.keys(JSON.parse(DESKTOP)));
  assert.deepEqual(endpoint.PLATFORMS, ["web", "desktop", "amiga-web", "msx-web"]);
});
