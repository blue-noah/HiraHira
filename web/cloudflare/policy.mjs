// Writes in a site's `_headers` the fingerprints of the scripts inside its pages (ADR 0055): the
// Content-Security-Policy lets those run, and no other. The build runs it last, so that the CI plays the
// game under the policy, and the deploy runs it again after visits.mjs has added a script.
//
// Usage: node web/cloudflare/policy.mjs <folder of the site>
import { createHash } from "node:crypto";
import { readFile, readdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

// The emulators' own pages have a policy of their own, without fingerprints.
const LEFT_OUT = /^(player|player-build|licenses)\//;
const PLACE = /(script-src [^;\n]*?)(?: SCRIPTS| 'sha256-[\w+/=]+')+/g;
// Cloudflare ignores a longer line, and the site would lose its policy without a word.
const LONGEST_LINE = 2000;

/// The fingerprints of the scripts inside a page. Data, such as JSON-LD, do not run and need none.
export function fingerprints(html) {
  return [...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\b[^>]*>/gi)]
    .filter(([, attributes, code]) => code.trim() && !/application\/ld\+json/i.test(attributes))
    .map(([, , code]) => `'sha256-${createHash("sha256").update(code).digest("base64")}'`);
}

/// `_headers` with the fingerprints of the given pages, in place of the mark or of those before.
export function fill(headers, pages) {
  const all = [...new Set(pages.flatMap(fingerprints))].sort();
  let places = 0;
  const filled = headers.replace(PLACE, (_, before) => {
    places += 1;
    return [before, ...all].join(" ");
  });
  if (places !== 1) throw new Error(`_headers: ${places} places for the scripts' fingerprints, not one`);
  if (filled.split("\n").some(line => line.length > LONGEST_LINE)) throw new Error(`_headers: a line is over ${LONGEST_LINE} characters`);
  return filled;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const folder = process.argv[2];
  if (!folder) throw new Error("usage: policy.mjs <folder of the site>");
  const paths = (await readdir(folder, { recursive: true })).filter(path => path.endsWith(".html") && !LEFT_OUT.test(path));
  const pages = await Promise.all(paths.map(path => readFile(join(folder, path), "utf8")));
  const file = join(folder, "_headers");
  await writeFile(file, fill(await readFile(file, "utf8"), pages));
  console.log(`${folder}: the policy knows the scripts of ${pages.length} pages`);
}
