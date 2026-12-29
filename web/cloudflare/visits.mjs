// Adds the script of Cloudflare Web Analytics (ADR 0034) to the pages of a site, as Pages did by itself
// and Workers do not (ADR 0054). The deploy workflow runs it on the package just before publishing:
// the pages in the repository and those the CI opens in a browser stay without it, and count no visit.
// The MSX site has no Web Analytics, and is left as it is.
//
// With Do Not Track or Global Privacy Control the script is not even asked for: the pages say that
// nothing is sent. The test is the statistics' own, `refused`, copied from the site's stats.js. The
// script finds its token in its own element, also when a script adds it.
//
// Usage: node web/cloudflare/visits.mjs <main | amiga | msx> <folder of the site>
import { readFile, readdir, writeFile } from "node:fs/promises";
import { join } from "node:path";

// Not secrets: every page of the site shows its own.
const TOKENS = { main: "d4427b9335a44f7ea6362dc3373023d7", amiga: "e79239726fcb4c79990b1fb3bb0e9d86" };
// The emulators' own pages are framed by /play, which already counts; /status says that nothing is
// sent anywhere.
const LEFT_OUT = /^((404|status)\.html|(player|player-build|licenses)\/.*)$/;

const [site, folder] = process.argv.slice(2);
if (!["main", "amiga", "msx"].includes(site) || !folder) throw new Error("usage: visits.mjs <main | amiga | msx> <folder>");
const token = TOKENS[site];
const pages = token ? (await readdir(folder, { recursive: true })).filter(path => path.endsWith(".html") && !LEFT_OUT.test(path)) : [];
if (token && !pages.includes("index.html")) throw new Error(`${folder} has no index.html`);

/// The element that goes in the pages.
async function loader() {
  // From its text, whatever Node makes of a .js file outside a package.
  const { refused } = await import(`data:text/javascript,${encodeURIComponent(await readFile(join(folder, "stats.js"), "utf8"))}`);
  if (refused({ doNotTrack: "1" }) !== true || refused({ globalPrivacyControl: true }) !== true || refused({}) !== false) {
    throw new Error("stats.js: refused() does not tell who asks for no tracking");
  }
  return `<script>
if (!(${refused})(navigator, window)) {
  const visits = document.createElement("script");
  visits.src = "https://static.cloudflareinsights.com/beacon.min.js";
  visits.dataset.cfBeacon = '{"token": "${token}"}';
  document.body.append(visits);
}
</script>`;
}

const script = token ? await loader() : "";
for (const path of pages) {
  const parts = (await readFile(join(folder, path), "utf8")).split("</body>");
  if (parts.length !== 2 || parts[0].includes("cloudflareinsights")) throw new Error(`${path}: no single place for the script, or it is there already`);
  await writeFile(join(folder, path), `${parts[0]}${script}\n</body>${parts[1]}`);
}
console.log(`${site}: ${pages.length} pages count their visits`);
