// Checks of the committed pages that need no browser (docs/plans/site.md): the site's own words
// against the game's data, and what every page must have. Usage: node --test web/smoke/pages.test.mjs
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";

import { load } from "../stats/load.mjs";

const read = path => readFile(new URL(`../../${path}`, import.meta.url), "utf8");
const game = JSON.parse(await read("site/data/game.json"));
const [home, play, status, lost, amiga, amigaPlay, amigaLost, msx, msxPlay, msxLost] = await Promise.all([
  "site/index", "site/play", "site/status", "site/404", "amiga/index", "amiga/play", "amiga/404", "msx/index",
  "msx/play", "msx/404",
].map(page => read(`web/${page}.html`)));
const flowers = game.seasons.flatMap(season => season.flowers);
const flowerPages = Object.fromEntries(await Promise.all(flowers.map(async ({ slug }) => [slug, await read(`web/site/flowers/${slug}.html`)])));
const PAGES = { ...flowerPages, home, play, status, lost, amiga, amigaPlay, amigaLost, msx, msxPlay, msxLost };

const count = (text, part) => text.split(part).length - 1;
const matches = (text, pattern) => [...text.matchAll(pattern)].map(([, found]) => found);

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
  "November", "December"];

/// Every month of a flowering period, from the first named to the last, across the new year if the
/// period runs through it.
function flowering(period) {
  const named = period.split(/[^A-Za-z]+/).map(word => MONTHS.indexOf(word)).filter(month => month >= 0);
  const [first, last] = [named[0], named.at(-1)];
  return Array.from({ length: (last + 12 - first) % 12 + 1 }, (_, step) => (first + step) % 12 + 1);
}

/// The card of a blossom.
const card = slug => home.split(`<article id="blossom-${slug}"`)[1].split("</article>")[0];

test("a flowering period runs from its first month to its last, across the new year", () => {
  assert.deepEqual(flowering("Late March – April"), [3, 4]);
  assert.deepEqual(flowering("Mid to late September"), [9]);
  assert.deepEqual(flowering("November – February"), [11, 12, 1, 2]);
});

test("every blossom has its card, and flowers in at least one month of its season", () => {
  for (const season of game.seasons) {
    for (const { slug } of season.flowers) {
      const [period] = matches(card(slug), /<span class="bloom">(.*?)<\/span>/g);
      for (const word of period.split(/[^A-Za-z]+/).filter(Boolean)) {
        assert.ok(MONTHS.includes(word) || /^(early|mid|late|to)$/i.test(word), `${slug}: ${word} in ${period}`);
      }
      assert.ok(flowering(period).some(month => season.months.includes(month)), `${slug}: ${period} is not in ${season.name}`);
    }
  }
  assert.equal(count(home, 'class="blossom-card" popover '), game.seasons.flatMap(season => season.flowers).length);
});

test("the year puts every flower within the months its card tells", () => {
  for (const [place, season] of game.seasons.entries()) {
    for (const { slug } of season.flowers) {
      const [period] = matches(card(slug), /<span class="bloom">(.*?)<\/span>/g);
      const at = Number(matches(home.split(`popovertarget="blossom-${slug}"`)[1], /--at: ([\d.]+)/g)[0]) + 3 * place;
      const line = home.split(`<article id="blossom-${slug}"`)[1].split("</article>")[1];
      const [from, long] = [/--from: (-?[\d.]+)/, /--long: ([\d.]+)/].map(value => Number(line.match(value)[1]));
      const months = flowering(period).map(month => (month + 9) % 12);
      const start = from + 3 * place;
      assert.ok(at >= start && at < start + long, `${slug}: at ${at}, blooms from ${start} for ${long}`);
      assert.equal(Math.floor(start), months[0], `${slug}: ${period}`);
      // A period that runs into March stops at the end of the page's year.
      const last = Math.min(months[0] + months.length, 12);
      assert.ok(start + long > last - 1 && start + long <= last, `${slug}: ${period} ends at ${start + long}`);
    }
  }
});

test("every flower has its page, in the site map, in llms.txt and in Markdown, with its story", async () => {
  const address = "https://hirahira.keepcalm.fun/";
  const [map, llms] = [await read("web/site/sitemap.xml"), await read("web/site/llms.txt")];
  assert.equal(count(map, "<loc>"), flowers.length + 1);
  for (const { slug } of flowers) {
    const page = flowerPages[slug];
    const story = matches(card(slug), /<\/p>\s*<p>(.*?)<\/p>/g)[0];
    assert.ok(page.includes(`<p>${story}</p>`), slug);
    assert.ok(home.includes(`<li><a href="/flowers/${slug}">`), slug);
    assert.ok(page.includes(`<link rel="canonical" href="${address}flowers/${slug}">`), slug);
    assert.ok(map.includes(`<loc>${address}flowers/${slug}</loc>`), slug);
    assert.ok(llms.includes(`(${address}flowers/${slug}.md)`), slug);
    const plain = story.replace(/<\/?(i|em)>/g, "*");
    for (const text of [await read(`web/site/flowers/${slug}.md`), await read("web/site/index.md")]) assert.ok(text.includes(plain), slug);
  }
  for (const page of [home, ...Object.values(flowerPages)]) {
    for (const data of matches(page, /<script type="(?:application\/ld\+json|speculationrules)">([\s\S]*?)<\/script>/g)) JSON.parse(data);
  }
});

test("the Markdown of the home page has every heading, question and answer of the page", async () => {
  const words = text => text.replace(/&#39;/g, "'").replace(/&amp;/g, "&").replace(/<[^>]*>|[*`|[\]]|\]?\(https?:[^)]*\)/g, " ").replace(/\s+/g, " ").trim();
  const markdown = words(await read("web/site/index.md"));
  const main = home.split("<main")[1].split("</main>")[0];
  for (const text of matches(main, /<(?:h2|h3|dt|dd|p)[^>]*>([\s\S]*?)<\/(?:h2|h3|dt|dd|p)>/g)) {
    assert.ok(markdown.replace(/ /g, "").includes(words(text).replace(/ /g, "")), words(text));
  }
});

test("the words about blossoms and seasons are complete sentences, their HTML balanced", () => {
  const cards = game.seasons.flatMap(season => season.flowers).map(flower => card(flower.slug));
  for (const one of cards) {
    const about = matches(one, /<\/p>\s*<p>(.*?)<\/p>/g)[0];
    const picture = matches(one, / alt="(.*?)"/g)[0];
    for (const text of [about, picture]) assert.match(text, /^(?!.* {2}).+\.$/, text);
    assert.equal(count(about, "<i>"), count(about, "</i>"), about);
    assert.match(one, /<span class="kanji" lang="ja">.+<\/span>/);
  }
  const captions = matches(home, /<figcaption><strong>.*?<\/strong>(.*?)<\/figcaption>/g);
  assert.equal(captions.length, game.seasons.length);
  for (const caption of captions) assert.match(caption, /^(?!.* {2}).+\.$/);
});

test("the controls name every key of the game", () => {
  const spoken = { yes: "Y or Enter to leave", no: "N or Esc to stay" };
  for (const [page, keys] of [[home, game.keys.web], [amiga, game.keys.amiga], [msx, game.keys.msx]]) {
    for (const [action, ways] of Object.entries(keys)) {
      if (action in spoken) continue;
      for (const way of ways) {
        assert.ok(page.includes(way.map(key => `<kbd>${key}</kbd>`).join(" ")), `${action}: ${way.join(" ")}`);
      }
    }
  }
  // The answers are told in words. In the browser Enter and Esc answer through the menu's keys.
  assert.deepEqual([game.keys.web.yes, game.keys.web.no], [[["Y"], ["Q"]], [["N"]]]);
  assert.ok(home.includes(`${spoken.yes}, ${spoken.no}`));
  assert.deepEqual([game.keys.amiga.yes, game.keys.amiga.no], [[["Y"], ["Q"], ["Enter"]], [["N"], ["Esc"]]]);
  assert.ok(amiga.includes("Y, Q or Return to leave, N or Esc to stay"));
  assert.deepEqual([game.keys.msx.yes, game.keys.msx.no], [[["Y"], ["Q"]], [["N"]]]);
  assert.ok(msx.includes("Y or Q to leave, N or Esc to stay"));
});

test("the game page tells the keys and the gestures, and iPhone and iPad players to update", () => {
  assert.ok(play.includes("Pond: ↑ ↓ choose · Enter confirm · Game: ← → move"));
  assert.ok(play.includes("M sound · Q quit</div>"));
  assert.equal(count(play, "<span><svg"), 5);
  assert.ok(play.includes("which offers WebGPU from iOS and iPadOS 26"));
  assert.ok(status.includes("update to iOS or iPadOS 26 and play in Safari"));
});

test("the statistics' script and the endpoint share the game's lists, and the page tells the fields", async () => {
  const [script, endpoint] = [await load("site/stats.js"), await load("cloudflare/functions/api/stats.js")];
  const shared = Object.keys(endpoint).filter(name => /^[A-Z_]+$/.test(name) && name in script);
  assert.ok(shared.length >= 12, shared.join(" "));
  for (const name of shared) assert.deepEqual(script[name], endpoint[name], name);
  assert.ok((await read("web/cloudflare/functions/api/stats.js")).includes(`{0,${script.ARCH_LENGTH - 1}}`));
  assert.equal(script.VERSION, game.version);
  for (const field of [...script.FIELDS.slice(1), ...script.OPENING_FIELDS.slice(1)]) assert.ok(home.includes(`<li><code>${field}</code>: `), field);
  assert.ok(home.includes("Do Not Track</em> or <em>Global Privacy Control</em>, nothing is sent"));
});

test("every check of the status page has its probe", () => {
  const checks = matches(status, /<li class="check" data-check="(.*?)"/g);
  assert.ok(checks.length > 0);
  for (const check of checks) assert.ok(status.includes(`"${check}": async`), check);
});

test("every image has its size and its description, and every page its landmarks", () => {
  for (const [name, page] of Object.entries(PAGES)) {
    for (const image of matches(page, /<img ([^>]*)>/g)) {
      for (const attribute of ["width", "height", "alt"]) assert.ok(image.includes(`${attribute}="`), `${name}: ${image}`);
    }
    assert.equal(count(page, "<h1"), 1, name);
    assert.ok(page.includes("@view-transition { navigation: auto; }"), name);
    // The game's page has no navigation to skip.
    if (name === "play") continue;
    for (const part of ['<a class="skip-link" href="#main">', '<header class="top">', '<main id="main"', "<footer>"]) {
      assert.ok(page.includes(part), `${name}: ${part}`);
    }
  }
});

test("the Amiga site offers both disks, points to their checksums and frames the player", () => {
  for (const disk of ["hirahira.adf", "hirahira-extra.adf"]) {
    assert.ok(amiga.includes(`href="/disks/${disk}" download`), disk);
  }
  assert.equal(count(amiga, '<dd>in <a href="/disks/SHA256SUMS">SHA256SUMS</a></dd>'), 2);
  assert.ok(amigaPlay.includes('src="/player/hirahira.html"'));
  assert.ok(amigaLost.includes("Please insert volume"));
});

test("the MSX site offers the ROM, points to its checksum and frames the player", () => {
  assert.ok(msx.includes('href="/rom/hirahira.rom" download'));
  assert.equal(count(msx, '<dd>in <a href="/rom/SHA256SUMS">SHA256SUMS</a></dd>'), 1);
  assert.equal(count(msx, '<figure class="rise"><img'), game.seasons.length);
  assert.ok(msxPlay.includes('src="/player/index.html"'));
  assert.ok(msxLost.includes("File not found"));
});

test("the three sites link one another", () => {
  const [web, onAmiga, onMsx] = ["", "amiga.", "msx."].map(name => `href="https://${name}hirahira.keepcalm.fun/"`);
  for (const link of [onAmiga, onMsx]) assert.ok(home.includes(link), link);
  for (const link of [web, onMsx]) assert.ok(amiga.includes(link), link);
  for (const link of [web, onAmiga]) assert.ok(msx.includes(link), link);
});

test("the Amiga site links Kickstart only at its legal sources", () => {
  const known = [
    "https://hirahira.keepcalm.fun/",
    "https://hirahira.keepcalm.fun/#statistics",
    "https://amiga.hirahira.keepcalm.fun/",
    "https://msx.hirahira.keepcalm.fun/",
    "https://www.amigaforever.com/",
    "https://www.hyperion-entertainment.com/",
    "https://github.com/CopperlineHQ/Copperline",
    "https://www.winuae.net/",
    "https://fs-uae.net/",
    "https://amiberry.com/",
    "https://aros.sourceforge.io/",
  ];
  const links = matches(amiga, /href="(http.*?)"/g);
  for (const link of links) assert.ok(known.includes(link), link);
  for (const source of known.slice(4, 6)) assert.ok(links.includes(source), source);
});
