// Adds the script of Cloudflare Web Analytics (ADR 0034) to the pages of a site, as Pages did by itself
// and Workers do not (ADR 0054). The deploy workflow runs it on the package just before publishing:
// the pages in the repository and those the CI opens in a browser stay without it, and count no visit.
//
// Every visit counts, also with Do Not Track or Global Privacy Control, as /statistics says: the script
// has no cookie and follows nobody. The notes of the games are another thing, and those are not sent.
//
// Usage: node web/cloudflare/visits.mjs <main | amiga | msx> <folder of the site>
import { readFile, readdir, writeFile } from "node:fs/promises";
import { join } from "node:path";

// Not secrets: every page of the site shows its own.
const TOKENS = { main: "d4427b9335a44f7ea6362dc3373023d7", amiga: "e79239726fcb4c79990b1fb3bb0e9d86", msx: "44c643b3fe8447959c7c026bd28543e0" };
// The emulators' own pages are framed by /play, which already counts; /status says that nothing is
// sent anywhere.
const LEFT_OUT = /^((404|status)\.html|(player|player-build|licenses)\/.*)$/;

const [site, folder] = process.argv.slice(2);
if (!Object.hasOwn(TOKENS, site) || !folder) throw new Error("usage: visits.mjs <main | amiga | msx> <folder>");
const pages = (await readdir(folder, { recursive: true })).filter(path => path.endsWith(".html") && !LEFT_OUT.test(path));
if (!pages.includes("index.html")) throw new Error(`${folder} has no index.html`);

const script = `<script type="module" src="https://static.cloudflareinsights.com/beacon.min.js" data-cf-beacon='{"token": "${TOKENS[site]}"}'></script>`;
for (const path of pages) {
  const parts = (await readFile(join(folder, path), "utf8")).split("</body>");
  if (parts.length !== 2 || parts[0].includes("cloudflareinsights")) throw new Error(`${path}: no single place for the script, or it is there already`);
  await writeFile(join(folder, path), `${parts[0]}${script}\n</body>${parts[1]}`);
}
console.log(`${site}: ${pages.length} pages count their visits`);
