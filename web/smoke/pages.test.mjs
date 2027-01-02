// Checks of the committed pages that need no browser (docs/plans/site.md): the site's own words
// against the game's data, and what every page must have. Usage: node --test web/smoke/pages.test.mjs
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readdir, readFile, stat } from "node:fs/promises";
import { test } from "node:test";

import { load } from "../stats/load.mjs";

const read = path => readFile(new URL(`../../${path}`, import.meta.url), "utf8");
const game = JSON.parse(await read("site/data/game.json"));
const [home, statistics, play, status, lost, amiga, amigaPlay, amigaLost, msx, msxPlay, msxLost, msxJa, msxJaPlay] = await Promise.all([
  "site/index", "site/statistics", "site/play", "site/status", "site/404", "amiga/index", "amiga/play", "amiga/404", "msx/index",
  "msx/play", "msx/404", "msx/ja/index", "msx/ja/play",
].map(page => read(`web/${page}.html`)));
const flowers = game.seasons.flatMap(season => season.flowers);
const flowerPages = Object.fromEntries(await Promise.all(flowers.map(async ({ slug }) => [slug, await read(`web/site/flowers/${slug}.html`)])));
const PAGES = { ...flowerPages, home, statistics, play, status, lost, amiga, amigaPlay, amigaLost, msx, msxPlay, msxLost, msxJa, msxJaPlay };

const count = (text, part) => text.split(part).length - 1;
/// The text of a decision, by the start of its file's name.
const decision = async number => read(`docs/adr/${(await readdir(new URL("../../docs/adr/", import.meta.url))).find(name => name.startsWith(number))}`);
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
  assert.equal(count(home, 'class="card" popover '), game.seasons.flatMap(season => season.flowers).length);
});

test("the calendar draws every flower in the months its card tells", () => {
  for (const { slug } of flowers) {
    const [period] = matches(card(slug), /<span class="bloom">(.*?)<\/span>/g);
    const row = home.split(`popovertarget="blossom-${slug}"`)[1].split("</button>")[0];
    const bars = [...row.matchAll(/--a: ([\d.]+); --b: ([\d.]+)/g)].map(([, from, to]) => [Number(from), Number(to)]);
    const drawn = bars.flatMap(([from, to]) => MONTHS.map((_, month) => month + 1).filter(month => month > from && month - 1 < to));
    assert.deepEqual([...drawn].sort((one, two) => one - two), [...flowering(period)].sort((one, two) => one - two), `${slug}: ${period}`);
    const page = flowerPages[slug].split('<ol class="when"')[1].split("</ol>")[0];
    assert.ok(bars.every(([from, to]) => page.includes(`--a: ${from}; --b: ${to}`)), slug);
  }
});

test("the bars of the calendar stand out on the page by 3 to 1, light and dark", async () => {
  const luminance = colour => [1, 3, 5].map(at => parseInt(colour.slice(at, at + 2), 16) / 255).map(part => (part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4)).reduce((sum, part, at) => sum + part * [0.2126, 0.7152, 0.0722][at], 0);
  const pages = matches(home, /--page: (#\w{6})/g);
  const bars = [...home.matchAll(/--day-of: (#\w{6}); --night-of: (#\w{6})/g)];
  assert.equal(pages.length, 2);
  assert.equal(bars.length, flowers.length);
  for (const [, ...both] of bars) both.forEach((bar, dark) => {
    const [low, high] = [luminance(bar), luminance(pages[dark])].sort((one, two) => one - two);
    assert.ok((high + 0.05) / (low + 0.05) >= 3, `${bar} on ${pages[dark]}`);
  });
});

test("the title pond has a petal for every choice of the game", async () => {
  const pond = home.split('id="pond"')[1].split("</section>")[0];
  assert.equal(game.choices.length, 5);
  assert.ok(pond.includes("Five petals") && pond.includes("with five large petals"));
  for (const { label } of game.choices) {
    assert.ok(pond.includes(`<strong>${label}</strong>`), label);
    assert.ok(new RegExp(`alt="[^"]*${label}`).test(pond), label);
    assert.ok(new RegExp(`Take the chosen petal:[^<]*${label}`).test(pond), label);
  }
});

test("the flowers' pages follow one another as in the calendar", () => {
  const year = matches(home, /popovertarget="blossom-([\w-]+)">/g);
  assert.equal(new Set(year).size, 24);
  year.forEach((slug, at) => {
    const [before] = matches(flowerPages[slug], /href="\/flowers\/([\w-]+)" rel="prev"/g);
    const [after] = matches(flowerPages[slug], /href="\/flowers\/([\w-]+)" rel="next"/g);
    assert.deepEqual([before, after], [year.at(at - 1), year[(at + 1) % 24]], slug);
  });
});

test("the statistics have their page, in Markdown too, and the old anchor leads to it", async () => {
  const [page, markdown, sitemap, llms] = await Promise.all(["statistics.html", "statistics.md", "sitemap.xml", "llms.txt"].map(name => read(`web/site/${name}`)));
  for (const [field] of [...game.statistics.fields.slice(1), ...game.statistics.opening_fields.slice(1)]) {
    assert.ok(page.includes(`<code>${field}</code>`) && markdown.includes(`\`${field}\``), field);
  }
  assert.ok(sitemap.includes("<loc>https://hirahira.keepcalm.fun/statistics</loc>") && llms.includes("/statistics.md"));
  assert.match(home, /id="statistics">(?:(?!<\/div>)[\s\S])*href="\/statistics"/);
});

test("the guide to the app is in the site map, in llms.txt and in Markdown, and the home page leads to it", async () => {
  const [page, markdown, sitemap, llms] = await Promise.all(["app.html", "app.md", "sitemap.xml", "llms.txt"].map(name => read(`web/site/${name}`)));
  for (const device of ["iPhone and iPad", "Android", "Computer, in Chrome or Edge", "Mac, in Safari"]) assert.ok(page.includes(`<h3>${device}</h3>`) && markdown.includes(device), device);
  assert.ok(sitemap.includes("<loc>https://hirahira.keepcalm.fun/app</loc>") && llms.includes("/app.md"));
  assert.ok(count(home, 'href="/app"') >= 3);
  // The wait before the kept copy opens, in the worker and in the words.
  assert.ok(page.includes("more than five seconds") && /\b5000\b/.test(await read("web/worker/play-worker.js")));
});

test("the numbers of the plates are those of the code and of the decisions", async () => {
  const plate = id => home.split(`id="${id}" aria-labelledby`)[1].split("</section>")[0];
  // The petal's triangles, drawn one by one.
  const drawn = count(matches(plate("petal"), /class="tri"[^>]* d="(.*?)"/g)[0], "M");
  assert.ok(plate("petal").includes(`<p>${drawn} triangles`), String(drawn));
  const [shader, colours] = [await read("crates/hirahira_render/src/petal.wgsl"), plate("petal")];
  for (const line of matches(colours, /<pre><code>([\s\S]*?)<\/code>/g)[0].split("\n")) assert.ok(shader.includes(line), line);
  assert.ok(shader.includes("const MIDDLE: f32 = 0.45;") && colours.includes("the middle one at 45%"));
  // The coats in the order of the shader, in the page and in its Markdown.
  const coats = ["Shape", "Colour", "Brush", "Rim", "Light"];
  assert.deepEqual(matches(plate("petal"), /<h3>(.*?)<\/h3>/g), coats);
  const steps = ["var colour = mix(", "let stroke = ", "let rim = ", "let highlight = "].map(step => shader.indexOf(step));
  assert.ok(steps.every((step, index) => step > (steps[index - 1] ?? 0)), `the shader paints in another order: ${steps}`);
  const told = (await read("web/site/index.md")).split("## One petal in five coats")[1].split("## One seed")[0];
  assert.deepEqual([...told.matchAll(/^#+ (.*)$/gm)].map(([, name]) => name), coats);
  // Each figure adds one coat to the one before it.
  const [flat, brushed, rimmed, lit] = matches(plate("petal"), /<li><svg[^>]*>([\s\S]*?)<\/svg>/g).slice(1);
  assert.ok(brushed.startsWith(flat) && rimmed.startsWith(brushed) && lit.startsWith(rimmed));
  assert.ok(brushed.includes("#brush") && !brushed.includes("#soft") && rimmed.includes("#soft") && lit.includes("#hl"));
  // The seed and its hashes.
  const [conformance, msx, amiga] = await Promise.all(["0025-", "0038-", "0024-"].map(decision));
  for (const [text, page] of [["8007f19c", "<strong>WebAssembly</strong> <code>8007f19c"], ["seed 2026", "seed 2026"], ["20 000 ticks", "20,000 ticks"], ["seven errors", "seven faults"]]) {
    assert.ok(conformance.includes(text) && plate("seed").includes(page), text);
  }
  assert.ok(amiga.includes("367c0065") && plate("seed").includes("367c0065"));
  // The copper: as many rows of swatches as sets, in the header of the painting.
  const painting = await readFile(new URL("../../assets/build/amiga/garden-spring.hhp", import.meta.url));
  assert.equal(count(plate("copper"), '<i style="background'), painting.readUInt16BE(14) * painting.readUInt16BE(18));
  assert.ok(plate("copper").includes(`Every ${painting.readUInt16BE(10)} rows`) && painting.readUInt16BE(14) === 17);
  // Each set beside the rows that use it: loaded at band k - 1, over at band k + 1, in two groups in
  // turn; the first only in the first band (assets/build/amiga/README.md).
  assert.deepEqual(matches(plate("copper"), /grid-area: (.*?)"/g), Array.from({ length: 17 }, (_, k) => (k === 0 ? "1 / 2 / 2" : `${k} / ${k % 2 === 1 ? 1 : 2} / ${Math.min(k + 2, 17)}`)));
  // The Z80's ticks.
  for (const time of ["19.7 ms", "16.7 ms", "3.6 ms", "94 ms", "1.2 s"]) assert.ok(msx.includes(time), time);
  for (const time of ["19.7 ms", "16.7 ms", "3.6 ms", "94 milliseconds", "1.2 seconds"]) assert.ok(plate("z80").includes(time), time);
});

test("the Amiga's falling pair is that of the game", async () => {
  const plate = amiga.split('id="pair" aria-labelledby')[1].split("</section>")[0];
  const [sprites, copper, chipset] = await Promise.all(["sprites", "copper", "../../../docs/adr/0024-amiga"].map((name, at) => read(`amiga/hirahira-amiga/src/${name}.${at < 2 ? "rs" : "md"}`)));
  assert.ok(sprites.includes("pub const WIDTH: i16 = 64;") && plate.includes("64 pixels wide"));
  assert.ok(sprites.includes("pub const SLOTS: usize = 15;") && plate.includes("a bank of fifteen colours"));
  assert.ok(sprites.includes("pub const GRID: i16 = 8;") && plate.includes("every 8th pixel"));
  assert.ok(sprites.includes("pub const SWITCH_SLACK: i16 = 1;") && plate.includes("one pixel off"));
  assert.ok(chipset.includes("2 and 3, 4 and 5, attached") && plate.includes("four sprites, attached two by two"));
  // Each flower's bank: as many colours as the sheet has, at the registers the copper loads.
  const first = Number(/FLOWER_FIRST: usize = (\d+)/.exec(copper)[1]);
  const spring = game.seasons[0].flowers.map(flower => flower.slug);
  const sheet = await readFile(new URL("../../assets/build/amiga/sprites-spring.hhb", import.meta.url));
  const banks = plate.split('<div class="bank"').slice(1);
  assert.equal(banks.length, 2);
  for (const [at, [slug, name]] of [["sakura", "Cherry"], ["fuji", "Wisteria"]].entries()) {
    const flower = spring.indexOf(slug);
    const colours = Array.from({ length: 15 }, (_, slot) => `#${sheet.toString("hex", 14 + 45 * flower + 3 * slot, 17 + 45 * flower + 3 * slot)}`);
    assert.deepEqual(matches(banks[at], /<i style="background: (#[0-9a-f]{6})"/g), colours);
    const start = first + 16 * flower;
    assert.ok(banks[at].includes(`${name}: colours ${start + 1} to ${start + 15}`), name);
  }
  // The two tints meet on the copper's grid, well inside the gap the page tells.
  const gap = Number(/is (\d+) pixels at its narrowest/.exec(plate)[1]);
  const points = matches(plate.split('class="right" d="')[1].split('"')[0], /M(\d+) /g).map(Number).filter(point => point > 0);
  const corner = 128 + 2 * 48 + 4;
  assert.ok(gap > 2 && points.length > 30 && points.every(point => (point + corner) % 8 === 0), String(points));
});

test("the Amiga's pond is drawn from the game's file, and tells its numbers", async () => {
  const plate = amiga.split('id="pond" aria-labelledby')[1].split("</section>")[0];
  const pond = JSON.parse(await read("site/data/pond.json"));
  for (const [file, sum] of Object.entries(pond.from)) {
    const now = createHash("sha256").update(await readFile(new URL(`../../${file}`, import.meta.url))).digest("hex");
    assert.equal(now, sum, `${file} has changed: run scripts/site-pond.py`);
  }
  const code = await read("amiga/hirahira-amiga/src/pond.rs");
  assert.ok(/KOI: usize = 3;/.test(code) && plate.includes("three koi"));
  assert.ok(/KOI_WIDTH: \w+ = 128;/.test(code) && plate.includes("a koi 128 pixels wide"));
  assert.ok(plate.includes(`${pond.colours.water} colours`) && plate.includes(`from ${pond.share[0]}% of its light to ${pond.share[1]}%`));
  // The same three files, whole and one by one.
  for (const layer of ["water", "koi", "front"]) assert.equal(count(plate, `src="/img/pond-${layer}.webp`), 2, layer);
});

test("the maps of the Amiga's disks have every block, and the assets of today", async () => {
  const plate = amiga.split('id="disks" aria-labelledby')[1].split("</section>")[0];
  const disks = JSON.parse(await read("site/data/amiga-disks.json"));
  const maps = plate.split('<figure class="map">').slice(1);
  assert.equal(maps.length, disks.length);
  for (const [at, disk] of disks.entries()) {
    for (const [file, size] of Object.entries(disk.assets)) {
      const now = (await stat(new URL(`../../assets/build/amiga/${file}`, import.meta.url))).size;
      assert.equal(now, size, `${file} has changed: run scripts/amiga-plates.py --disks (README.md)`);
    }
    // The list under the map accounts for the whole floppy, and the drawing agrees with it.
    const told = Object.fromEntries([...maps[at].matchAll(/<div class="(\w+)"><dt>[^<]+<\/dt><dd>([\d,]+) blocks/g)].map(([, kind, blocks]) => [kind, Number(blocks.replace(",", ""))]));
    assert.equal(Object.values(told).reduce((sum, blocks) => sum + blocks, 0), 1760);
    const kinds = {};
    for (const [kind, blocks] of disk.runs) kinds[kind] = (kinds[kind] ?? 0) + blocks;
    assert.deepEqual(told, Object.fromEntries(Object.keys(told).map(kind => [kind, kinds[kind]])));
    for (const [, kind, path] of maps[at].matchAll(/<path class="(\w+)" d="(.*?)"/g)) {
      assert.equal(matches(path, /h1v(\d+)h-1z/g).reduce((sum, blocks) => sum + Number(blocks), 0), told[kind], kind);
    }
  }
  const paintings = disks[0].runs.filter(([kind]) => kind === "paintings").reduce((sum, [, blocks]) => sum + blocks, 0);
  assert.ok(paintings > 704 && paintings < 790 && plate.includes("more than two fifths of the disk"));
});

test("the MSX's plates tell what the sources of its ROM say", async () => {
  const plate = id => msx.split(`id="${id}" aria-labelledby`)[1].split("</section>")[0];
  const [sprites, assets, makefile, plan, saves] = await Promise.all([
    read("crates/hirahira_assets/src/msx/sprites.rs"), read("crates/hirahira_assets/src/msx/mod.rs"), read("msx/Makefile"), read("docs/plans/msx-port.md"), decision("0048-"),
  ]);
  // The palettes: every entry drawn, but those one sees through.
  const first = Number(/FIRST_SET: usize = (\d+);/.exec(sprites)[1]);
  const [fixed, ...seasons] = plate("palettes").split("<svg").slice(1).map(svg => count(svg.split("</svg>")[0], "h1v1h-1z"));
  assert.equal(fixed, 256);
  assert.deepEqual(seasons, game.seasons.map(() => 256 - 1 - (16 - first)));
  assert.ok(plate("palettes").includes(`The upper ${first * 16} are for the painting`) && 16 - first === 7);
  assert.ok(plan.includes("256 entries from 32 768 colours") && plate("palettes").includes("out of 32,768"));
  assert.ok(assets.includes("BLOSSOM_WEIGHT: usize = 16;") && plate("palettes").includes("counts sixteen times"));
  assert.ok(assets.includes("FADE_STEPS: usize = 8;") && plate("palettes").includes("eight palettes"));
  // The sprite: 16 × 16 dots, and the bytes of a line agree with the drawing.
  const sprite = plate("sprite");
  assert.ok(plan.includes("**64 sprites, 16 per line.**") && sprite.includes("up to sixteen sprites"));
  const set = first + game.seasons[0].flowers.findIndex(flower => flower.slug === "sakura");
  assert.ok(sprite.includes(`here row ${set}`) && sprite.includes(`digit 1 is colour ${set * 16 + 1} and digit F is colour ${set * 16 + 15}`));
  const colours = matches(sprite.split('<div class="bank"')[1], /background: (#[0-9a-f]{6})/g);
  assert.equal(colours.length, 15);
  const digits = matches(sprite, /<code>([0-9A-F]{2})<\/code>/g).join("");
  assert.equal(digits.length, 16);
  const line = Number(/class="line" x="0" y="(\d+)"/.exec(sprite)[1]);
  const dots = Array(16).fill("0");
  for (const [, colour, path] of sprite.matchAll(/<path fill="(#[0-9a-f]{6})" d="(.*?)"/g)) {
    for (const [, x, y, wide] of path.matchAll(/M(\d+) (\d+)h(\d+)v1/g)) {
      if (Number(y) === line) dots.fill((colours.indexOf(colour) + 1).toString(16).toUpperCase(), Number(x), Number(x) + Number(wide));
    }
  }
  assert.equal(dots.join(""), digits);
  // The cartridge: 1 MB in all, and the drawing agrees with the list.
  const map = plate("cartridge");
  const told = Object.fromEntries([...map.matchAll(/<div class="(\w+)"><dt>[^<]+<\/dt><dd>(\d+) KB/g)].map(([, kind, size]) => [kind, Number(size)]));
  assert.equal(Object.values(told).reduce((sum, size) => sum + size, 0), 1024);
  for (const [, kind, path] of map.matchAll(/<path class="(\w+)" d="(.*?)"/g)) {
    assert.equal(matches(path, /h1v(\d+)h-1z/g).reduce((sum, size) => sum + Number(size), 0), told[kind], kind);
  }
  assert.ok(makefile.includes("the last 128 KB, blank") && map.includes("The last 128 KB are blank") && told.system === 128);
  assert.ok(saves.includes("A record of 256 bytes at each save") && map.includes("256 bytes at a time"));
  assert.ok(assets.includes("Nothing is packed") && map.includes("Nothing here is packed"));
});

test("every flower has its page, in the site map, in llms.txt and in Markdown, with its story", async () => {
  const address = "https://hirahira.keepcalm.fun/";
  const [map, llms] = [await read("web/site/sitemap.xml"), await read("web/site/llms.txt")];
  assert.equal(count(map, "<loc>"), flowers.length + 3);
  for (const { slug } of flowers) {
    const page = flowerPages[slug];
    const story = matches(card(slug), /<\/p>\s*<p>(.*?)<\/p>/g)[0];
    assert.ok(page.includes(`<p>${story}</p>`), slug);
    assert.ok(card(slug).includes(`<a href="/flowers/${slug}">`), slug);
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
  for (const text of matches(main, /<(?:h2|h3|h4|dt|dd|p)(?: [^>]*)?>([\s\S]*?)<\/(?:h2|h3|h4|dt|dd|p)>/g)) {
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
    assert.match(one, /<p class="ja" lang="ja">.+<\/p>/);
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
  assert.ok(play.includes('class="hint">← → move · ↑ rotate'));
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
  const told = await read("web/site/statistics.html");
  for (const field of [...script.FIELDS.slice(1), ...script.OPENING_FIELDS.slice(1)]) assert.ok(told.includes(`<li><code>${field}</code>: `), field);
  assert.ok(told.includes("Do Not Track</em> or <em>Global Privacy Control</em>, none of these notes is sent"));
  assert.ok(told.includes("Cloudflare Web Analytics counts all of them, without cookies"));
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
  for (const page of [amiga, msx]) assert.equal(count(page.split('<div class="shots machine"')[1].split("</section>")[0], "<figure><img"), game.seasons.length);
  assert.ok(msxPlay.includes('src="/player/index.html"'));
  assert.ok(msxLost.includes("File not found"));
});

test("the MSX pages in Japanese have all that the English ones have, and each leads to the other", async () => {
  const ids = page => matches(page.split("<main")[1], /\bid="([^"]+)"/g);
  const rows = page => count(page.split('scope="col"').at(-1), '<th scope="row">');
  assert.deepEqual(ids(msxJa), ids(msx));
  for (const [page, english] of [[msxJa, msx], [msxJaPlay, msxPlay]]) {
    assert.ok(page.includes('<html lang="ja">'));
    assert.equal(rows(page), rows(english));
    // Every key of the English table, in the same order.
    assert.deepEqual(matches(page, /<kbd>([^<]+)<\/kbd>/g), matches(english, /<kbd>([^<]+)<\/kbd>/g));
    // No word of the joystick is left in English.
    assert.doesNotMatch(page.split("<tbody>").at(-1).split("</tbody>")[0], /button|<td>(Left|Up|Down)/i);
  }
  assert.deepEqual(matches(msxJa, /<dd>(\d+ KB)<\/dd>/g), matches(msx, /<dd>(\d+ KB)<\/dd>/g));
  for (const [page, there] of [[msx, "/ja/"], [msxPlay, "/ja/play"], [msxJa, "/"], [msxJaPlay, "/play"]]) assert.ok(page.includes(`<a href="${there}" hreflang="`), there);
  const map = await read("web/msx/sitemap.xml");
  for (const [language, address] of [["en", "/"], ["ja", "/ja/"]]) {
    const whole = `https://msx.hirahira.keepcalm.fun${address}`;
    for (const page of [msx, msxJa]) assert.ok(page.includes(`<link rel="alternate" hreflang="${language}" href="${whole}">`));
    assert.ok(map.includes(`<loc>${whole}</loc>`));
    assert.equal(count(map, `hreflang="${language}" href="${whole}"`), 2);
  }
  assert.ok(msxJa.includes('href="/rom/hirahira.rom" download') && msxJaPlay.includes('src="/player/index.html"'));
});

test("the sizes of the disks and of the ROM are those scripts/site.sh asks of the files", async () => {
  const script = await read("scripts/site.sh");
  for (const [page, file, times] of [[amiga, "hirahira.adf", 2], [msx, "hirahira.rom", 1]]) {
    const [size] = matches(script, new RegExp(`${file.replace(".", "\\.")} (\\d+)`, "g"));
    const told = matches(page, /<dt>Size<\/dt><dd>([\d\s]+)bytes/g).map(one => one.replace(/\s/g, ""));
    assert.deepEqual(told, Array(times).fill(size), file);
  }
});

test("the pages of the two emulators count how long they were open, each as its own platform, and say so", () => {
  for (const [page, platform] of [[amigaPlay, "amiga-web"], [msxPlay, "msx-web"]]) {
    assert.match(page, new RegExp(`import\\("/stats\\.js\\?v=[0-9a-f]{12}"\\)\\.then\\(.*watchPage\\(window, "${platform}"\\)`));
    assert.ok(page.includes("sends an anonymous note of how long you looked at it when you leave it, and one more each time you come back for a minute or longer"), platform);
  }
});


test("the app opens the game, and its pictures are there with the sizes it tells", async () => {
  const manifest = JSON.parse(await read("web/site/site.webmanifest"));
  assert.deepEqual([manifest.id, manifest.start_url, manifest.scope, manifest.shortcuts[0].url], ["/", "/play", "/play", "/play?today"]);
  const folder = new URL("../../web/site", import.meta.url).pathname;
  for (const { src, sizes, form_factor: form } of [...manifest.icons, ...manifest.screenshots]) {
    const picture = await readFile(`${folder}${src.split("?")[0]}`);
    // The size in a PNG's IHDR, or in a lossy WebP's first frame.
    const size = src.includes(".png") ? [picture.readUInt32BE(16), picture.readUInt32BE(20)] : [picture.readUInt16LE(26) & 0x3fff, picture.readUInt16LE(28) & 0x3fff];
    assert.equal(size.join("x"), sizes, src);
    if (form) assert.equal(form, size[0] > size[1] ? "wide" : "narrow", src);
  }
});

test("the Amiga and MSX players are apps of their own, with a worker that is never cached", async () => {
  for (const [site, page] of [["amiga", amigaPlay], ["msx", msxPlay]]) {
    const manifest = JSON.parse(await read(`web/${site}/site.webmanifest`));
    assert.deepEqual([manifest.id, manifest.start_url, manifest.scope], ["/play", "/play", "/play"]);
    for (const { src, sizes } of manifest.icons) {
      const picture = await readFile(new URL(`../../web/${site}${src}`, import.meta.url));
      assert.equal(`${picture.readUInt32BE(16)}x${picture.readUInt32BE(20)}`, sizes, `${site} ${src}`);
    }
    const headers = await read(`web/${site}/_headers`);
    assert.ok(headers.includes("/play-worker.js\n  Cache-Control: no-store") && headers.includes("/player-build/*\n  Cache-Control: public, max-age=31536000, immutable"));
    assert.ok(page.includes('rel="manifest"') && page.includes("keepUp(() => started"));
  }
});

test("the MSX player's big files have a type that Cloudflare compresses, at the addresses the build gives them", async () => {
  const [headers, build] = await Promise.all(["web/msx/_headers", "scripts/build-msx-site.sh"].map(read));
  for (const file of ["rom/hirahira.rom", "player/bluemsx.data"]) {
    assert.ok(headers.includes(`/player-build/:build/${file}\n  Content-Type: application/wasm\n`), file);
    assert.ok(build.match(/^files=\((.*)\)$/m)[1].split(" ").includes(file), `${file} is not in the build`);
  }
});

test("the service worker is never cached, the page asks for it, and the way back answers no request", async () => {
  const [headers, worker, removal] = await Promise.all(["web/_headers", "web/worker/play-worker.js", "web/worker/removal-worker.js"].map(read));
  assert.ok(headers.includes("/play-worker.js\n  Cache-Control: no-store"));
  assert.equal(play.includes('serviceWorker?.register("/play-worker.js"'), /^keep = true$/m.test(await read("site/data/offline.toml")));
  assert.ok(play.includes('<meta name="hirahira-build" content="">'), "scripts/offline.py writes the build's name");
  for (const page of [home, status, statistics]) assert.ok(!page.includes("serviceWorker"));
  for (const one of [worker, removal]) assert.ok(one.includes("self.skipWaiting()"));
  assert.ok(!removal.includes('"fetch"') && removal.includes("registration.unregister()"));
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
    "https://hirahira.keepcalm.fun/statistics",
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
