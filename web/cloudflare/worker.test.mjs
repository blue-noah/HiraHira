// The tests of the three Workers (ADR 0054), with a mock of the files' binding: what the code answers,
// and that the configurations and the headers keep what the code counts on.
// Usage: node --test web/cloudflare/worker.test.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cp, mkdir, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { runInNewContext } from "node:vm";
import { fileURLToPath, pathToFileURL } from "node:url";
import { fill } from "./policy.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const read = path => readFile(join(here, path), "utf8");

// A copy inside a package of modules, whatever Node makes of a plain .js file outside one.
const copy = await mkdtemp(join(tmpdir(), "hirahira-worker-"));
for (const path of ["worker.js", "files.js", "functions"]) await cp(join(here, path), join(copy, path), { recursive: true });
await writeFile(join(copy, "package.json"), '{"type":"module"}');
const [main, files] = await Promise.all(["worker.js", "files.js"].map(async file => (await import(pathToFileURL(join(copy, file)))).default));

/// The files' binding: it knows the 404 page only, with the headers a file of a year would have.
const ASSETS = {
  asked: [],
  async fetch(url) {
    this.asked.push(new URL(url).pathname);
    return new Response("the site's 404", { headers: { "Content-Type": "text/html", "Cache-Control": "public, max-age=31536000, immutable", ETag: '"1"' } });
  },
};

test("a path that matches no file gets the 404 page, and nobody keeps the answer", async () => {
  for (const worker of [main, files]) {
    for (const path of ["/v/none/hirahira.js", "/nothing", "/api/none", "/api/statsx"]) {
      const response = await worker.fetch(new Request(`https://hirahira.keepcalm.fun${path}`), { ASSETS });
      assert.equal(response.status, 404, path);
      assert.equal(response.headers.get("Cache-Control"), "no-store", path);
      assert.equal(response.headers.get("ETag"), null, path);
      assert.equal(await response.text(), "the site's 404");
      assert.equal(ASSETS.asked.at(-1), "/404");
    }
  }
  const head = await files.fetch(new Request("https://amiga.hirahira.keepcalm.fun/nothing", { method: "HEAD" }), { ASSETS });
  assert.deepEqual([head.status, await head.text()], [404, ""]);
});

test("the endpoint of the statistics answers on the main site only", async () => {
  const ask = (worker, init, path = "/api/stats") => worker.fetch(new Request(`https://hirahira.keepcalm.fun${path}`, init), { ASSETS });
  assert.equal((await ask(main)).status, 405);
  assert.equal((await ask(main, undefined, "/api/stats/")).status, 405);
  const refused = { method: "POST", body: "{}", headers: { "Content-Type": "text/plain", "Sec-GPC": "1" } };
  assert.equal((await ask(main, refused)).status, 204);
  assert.equal((await ask(files, refused)).status, 404);
});

test("the configuration leaves the paths without a file to the code, and keeps no logs", async () => {
  const config = await read("cloudflare.config.ts");
  const folders = await read("vite.config.js");
  for (const [site, name, code, domain, folder] of [
    ["main", "hirahira", "worker.js", "hirahira", "dist"],
    ["amiga", "hirahira-amiga", "files.js", "amiga.hirahira", "dist-amiga"],
    ["msx", "hirahira-msx", "files.js", "msx.hirahira", "dist-msx"],
  ]) {
    assert.ok(config.includes(`${site}: { name: "${name}", entrypoint: "${code}", domain: "${domain}.keepcalm.fun" }`), site);
    assert.ok(folders.includes(`${site}: "${folder}"`), site);
  }
  assert.ok(config.includes("ASSETS: bindings.assets()"));
  assert.ok(!config.includes("notFoundHandling"), "Cloudflare would answer by itself, with the headers of the path");
  assert.ok(config.includes("observability: { enabled: false }"));
  assert.ok(config.includes('main ? { runWorkerFirst: ["/api/*"] } : {}'));
});

test("a site is on its domain, and not on workers.dev too", async () => {
  const config = await read("cloudflare.config.ts");
  assert.ok(config.includes('triggers: [triggers.fetch({ pattern: `${site.domain}/*`, zone: "keepcalm.fun" })]'));
  assert.ok(config.includes("workersDev: false") && config.includes("previewUrls: false"));
});

test("the headers have what Pages added by itself, and no path sets one twice", async () => {
  for (const site of ["", "amiga/", "msx/"]) {
    const headers = await read(`../${site}_headers`);
    assert.ok(headers.includes("/*\n  X-Content-Type-Options: nosniff\n  Referrer-Policy: strict-origin-when-cross-origin\n"), site);
    assert.ok(headers.includes("https://:worker.:account.workers.dev/*\n  X-Robots-Tag: noindex\n"), site);
    const everywhere = headers.match(/^\/\*\n((?: {2}.*\n)+)/m)[1].match(/^ {2}[^:]+/gm);
    const others = headers.replace(/^\/\*\n(?: {2}.*\n)+/m, "");
    // A rule may take off the value of `/*` and set its own.
    const taken = [...others.matchAll(/^ {2}! (.*)\n {2}\1: /gm)].map(match => match[1]);
    for (const name of everywhere.filter(name => !taken.includes(name.trim()))) assert.ok(!others.includes(`${name}:`), `${site} ${name}: two values would be joined`);
  }
});

test("the policy lets the pages' own scripts run, once each, and is written again after a change", async () => {
  const page = code => `<body><script type="application/ld+json">{}</script><script type="module">${code}</script></body>`;
  const hash = code => `'sha256-${createHash("sha256").update(code).digest("base64")}'`;
  for (const site of ["", "amiga/", "msx/"]) {
    const headers = await read(`../${site}_headers`);
    const first = fill(headers, [page("one()"), page("one()"), page("two()")]);
    assert.ok(!first.includes(" SCRIPTS"), site);
    assert.deepEqual(first.match(/'sha256-[^']+'/g), [hash("one()"), hash("two()")].sort(), site);
    assert.equal(fill(first, [page("three()")]), headers.replace("SCRIPTS", hash("three()")), site);
  }
  assert.throws(() => fill("/*\n  X-Frame-Options: DENY\n", []), "no policy to fill");
  const many = Array.from({ length: 40 }, (_, index) => page(`${index}`));
  await assert.rejects(async () => fill(await read("../_headers"), many), "a line Cloudflare would ignore");
});

test("the script of the visits goes once in every page, and not in the 404, in /status nor in the players", async () => {
  const page = "<!doctype html><body><p>a page</p></body></html>";
  const paths = ["index.html", "play.html", "flowers/ume.html", "404.html", "status.html", "player/index.html", "player-build/1/index.html"];
  const run = (site, folder) => execFileSync("node", [join(here, "visits.mjs"), site, folder], { stdio: "pipe" });
  for (const site of ["main", "amiga", "msx"]) {
    const folder = await mkdtemp(join(tmpdir(), "hirahira-visits-"));
    for (const path of paths) {
      await mkdir(join(folder, path, ".."), { recursive: true });
      await writeFile(join(folder, path), page);
    }
    await cp(join(here, `../${site === "main" ? "site" : site}/stats.js`), join(folder, "stats.js"));
    run(site, folder);
    for (const [index, path] of paths.entries()) {
      const count = (await readFile(join(folder, path), "utf8")).split("static.cloudflareinsights.com/beacon.min.js").length - 1;
      assert.equal(count, site !== "msx" && index < 3 ? 1 : 0, `${site} ${path}`);
    }
    if (site !== "msx") assert.throws(() => run(site, folder), "a second time");
  }
});

test("with Do Not Track or Global Privacy Control no page asks for the script of the visits", async () => {
  const folder = await mkdtemp(join(tmpdir(), "hirahira-visits-"));
  await writeFile(join(folder, "index.html"), "<!doctype html><body></body>");
  await cp(join(here, "../site/stats.js"), join(folder, "stats.js"));
  const visits = () => execFileSync("node", [join(here, "visits.mjs"), "main", folder], { stdio: "pipe" });
  visits();
  const html = await readFile(join(folder, "index.html"), "utf8");
  const code = html.slice(html.indexOf("<script>") + "<script>".length, html.lastIndexOf("</script>"));
  assert.ok(!html.includes("<script "), "nothing the browser loads by itself");
  const asked = (navigator, page = {}) => {
    const added = [];
    const document = { createElement: name => ({ name, dataset: {} }), body: { append: element => added.push(element) } };
    runInNewContext(code, { navigator, window: page, document });
    return added;
  };
  for (const [navigator, page] of [[{ doNotTrack: "1" }], [{ globalPrivacyControl: true }], [{ doNotTrack: "1", globalPrivacyControl: true }], [{ msDoNotTrack: "1" }], [{}, { doNotTrack: "1" }]]) {
    assert.deepEqual(asked(navigator, page), [], JSON.stringify([navigator, page]));
  }
  for (const navigator of [{}, { doNotTrack: null, globalPrivacyControl: false }, { doNotTrack: "0" }, { doNotTrack: "unspecified" }]) {
    const [script, ...more] = asked(navigator);
    assert.deepEqual([script.name, script.src, more.length], ["script", "https://static.cloudflareinsights.com/beacon.min.js", 0], JSON.stringify(navigator));
    assert.match(JSON.parse(script.dataset.cfBeacon).token, /^[0-9a-f]{32}$/);
  }
  // Without the statistics' own test nothing is published.
  await writeFile(join(folder, "index.html"), "<!doctype html><body></body>");
  await writeFile(join(folder, "stats.js"), "export const refused = () => false;");
  assert.throws(visits);
});
