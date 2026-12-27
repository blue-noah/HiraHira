// The site's smoke test (docs/plans/site.md): serves `web/site` and the Amiga site `web/amiga` the
// way Cloudflare Pages does and checks every page in Chromium. Each check names the requirement it
// measures.
//
// Usage: npm ci --prefix web/smoke && node web/smoke/smoke.mjs [site folder] [amiga site folder] [msx site folder]
import { chromium } from 'playwright';
import { serve } from './serve.mjs';

const folder = process.argv[2] ?? new URL('../site', import.meta.url).pathname;
const amigaFolder = process.argv[3] ?? new URL('../amiga', import.meta.url).pathname;
const msxFolder = process.argv[4] ?? new URL('../msx', import.meta.url).pathname;
const server = await serve(folder);
const amigaServer = await serve(amigaFolder);
const msxServer = await serve(msxFolder);
const mainOrigin = `http://127.0.0.1:${server.address().port}`;
const amigaOrigin = `http://127.0.0.1:${amigaServer.address().port}`;
const msxOrigin = `http://127.0.0.1:${msxServer.address().port}`;
// The origin of the site being checked: the main one, then the Amiga's and the MSX's.
let origin = mainOrigin;
const browser = await chromium.launch();
const failures = [];
let passed = 0;

function check(name, condition, detail = '') {
  if (condition) {
    passed += 1;
  } else {
    failures.push(detail ? `${name}: ${detail}` : name);
  }
}

// Opens `path` in a fresh page and collects its errors: uncaught exceptions and console errors,
// except the one Chromium logs for the document itself when it answers 404.
async function open(context, path) {
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('console', (message) => {
    const own404 = message.text().includes('status of 404') && message.location().url === `${origin}${path}`;
    if (message.type() === 'error' && !own404) errors.push(message.text());
  });
  const response = await page.goto(`${origin}${path}`, { waitUntil: 'load' });
  return { page, errors, response };
}

// A3, A4: one <h1>, no skipped heading level, and the landmarks.
async function structure(page) {
  return page.evaluate(() => {
    const levels = [...document.querySelectorAll('h1, h2, h3, h4, h5, h6')].map((h) => Number(h.tagName[1]));
    const skipped = levels.some((level, index) => index > 0 && level > levels[index - 1] + 1);
    return {
      h1: levels.filter((level) => level === 1).length,
      skipped,
      landmarks: ['header', 'header nav', 'main', 'footer'].every((selector) => document.querySelector(selector)),
      mains: document.querySelectorAll('main').length,
    };
  });
}

// L1: nothing wider than the window.
function overflows(page) {
  return page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
}

// K1: the first Tab shows the skip link, and Enter on it moves the focus into <main>.
async function skipLink(page, label) {
  await page.keyboard.press('Tab');
  const first = await page.evaluate(() => {
    const element = document.activeElement;
    const box = element.getBoundingClientRect();
    return { skip: element.matches('.skip-link'), visible: box.top >= 0 && box.height > 0 };
  });
  check(`${label}: the first Tab lands on the skip link (K1)`, first.skip && first.visible, JSON.stringify(first));
  if (!first.skip) return;
  await page.keyboard.press('Enter');
  const inMain = await page.evaluate(() => Boolean(document.activeElement.closest('main')));
  check(`${label}: Enter on the skip link moves the focus into <main> (K1)`, inMain);
}

// Runs one part of the test: an exception fails that part, and the others still run.
async function part({ title, options }, body) {
  const context = await browser.newContext(options);
  context.setDefaultTimeout(5000);
  try {
    await body(context);
  } catch (error) {
    failures.push(`${title}: ${error.message.split('\n')[0]}`);
  } finally {
    await context.close();
  }
}

const started = performance.now();
try {
  // The landing page, at 1280 px.
  await part({ title: '/ at 1280 px', options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    const { page, errors, response } = await open(context, '/');
    check('/ answers 200', response.status() === 200, String(response.status()));
    const shape = await structure(page);
    check('/ has one <h1> and no skipped heading level (A3)', shape.h1 === 1 && !shape.skipped, JSON.stringify(shape));
    check('/ has the landmarks (A4)', shape.landmarks && shape.mains === 1);
    check('/ does not scroll sideways at 1280 px (L1)', !(await overflows(page)));
    check('/ shows the navigation links at 1280 px', await page.isVisible('#site-menu a[href="/#flowers"]'));
    const images = await page.evaluate(() => {
      const all = [...document.querySelectorAll('main img')];
      const hero = document.querySelector('.hero img');
      return {
        hero: hero?.getAttribute('fetchpriority') === 'high' && !hero.hasAttribute('loading'),
        lazy: all.filter((image) => image !== hero).every((image) => image.loading === 'lazy'),
        sized: all.every((image) => image.getAttribute('width') && image.getAttribute('height')),
      };
    });
    check('/ loads the hero first and every other image lazily (P10)', images.hero && images.lazy, JSON.stringify(images));
    check('/ gives every image its size (P11)', images.sized);
    await skipLink(page, '/');

    // K4: a blossom card opens with Enter and closes with Esc, giving the focus back.
    const blossom = page.locator('button.blossom').first();
    await blossom.focus();
    await page.keyboard.press('Enter');
    const card = page.locator('.blossom-card:popover-open');
    check('/ opens a blossom card with Enter (K4)', (await card.count()) === 1);
    await page.keyboard.press('Escape');
    check('/ closes the blossom card with Esc (K4)', (await card.count()) === 0);
    check('/ gives the focus back to the blossom (K4)', await blossom.evaluate((element) => element === document.activeElement));

    // The way to the game.
    const play = page.locator('header a[href="/play"]');
    check('/ links to /play from the header', (await play.count()) === 1);
    check('/ links to the Amiga site', (await page.locator('footer a[href="https://amiga.hirahira.keepcalm.fun/"]').count()) === 1);
    check('/ has no console or script errors (C3)', errors.length === 0, errors.join(' | '));
  });

  // The landing page on a phone, 390 px.
  const phone = { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true };
  await part({ title: '/ at 390 px', options: phone }, async (context) => {
    const { page, errors } = await open(context, '/');
    check('/ does not scroll sideways at 390 px (L1)', !(await overflows(page)));
    check('/ hides the links behind the menu button at 390 px (L2)', !(await page.isVisible('#site-menu a[href="/#flowers"]')));
    const button = page.locator('.menu-button');
    check('/ shows the menu button at 390 px (L2)', await button.isVisible());
    const target = await button.boundingBox();
    check('/ menu button is at least 44 px tall (L3)', target && target.height >= 44, JSON.stringify(target));
    await button.focus();
    await page.keyboard.press('Enter');
    check('/ opens the phone menu with Enter (K3)', await page.isVisible('#site-menu a[href="/#flowers"]'));
    await page.keyboard.press('Escape');
    check('/ closes the phone menu with Esc (K3)', !(await page.isVisible('#site-menu a[href="/#flowers"]')));
    check('/ gives the focus back to the menu button (K3)', await button.evaluate((element) => element === document.activeElement));
    await button.click();
    await page.click('#site-menu a[href="/#flowers"]');
    check('/ closes the phone menu when a link is followed', !(await page.isVisible('#site-menu a[href="/#flowers"]')));
    check('/ at 390 px has no console or script errors (C3)', errors.length === 0, errors.join(' | '));
  });

  // ADR 0047, the year. The first load, its weight and what moves while it arrives (P3, P6b).
  for (const [name, options] of [['1440 px', { viewport: { width: 1440, height: 900 } }], ['800 px', { viewport: { width: 800, height: 1100 } }], ['390 px', phone]]) {
    await part({ title: `/ first load at ${name}`, options }, async (context) => {
      const page = await context.newPage();
      const session = await context.newCDPSession(page);
      let bytes = 0;
      const pictures = new Set();
      await session.send('Network.enable');
      // The captures of the game are lazy: near the first screen of a phone the browser may take one early.
      session.on('Network.responseReceived', ({ requestId, response }) => { if (response.url.includes('.webp')) pictures.add(requestId); });
      session.on('Network.loadingFinished', ({ requestId, encodedDataLength }) => { if (!pictures.has(requestId)) bytes += encodedDataLength; });
      await page.addInitScript(() => {
        window.shift = 0;
        new PerformanceObserver((list) => list.getEntries().forEach(({ value }) => { window.shift += value; })).observe({ type: 'layout-shift', buffered: true });
      });
      await page.goto(`${origin}/`, { waitUntil: 'networkidle' });
      check(`/ first loads within 50 KB at ${name} (P6b)`, bytes > 0 && bytes <= 50 * 1024, `${(bytes / 1024).toFixed(1)} KB`);
      const shift = await page.evaluate(() => window.shift);
      check(`/ does not move while it loads at ${name} (P3)`, shift < 0.01, String(shift));
    });
  }

  // The scroll of the page carries the year by, and a flower reached with the keyboard is in view.
  const inView = (element) => {
    const { left, right } = element.getBoundingClientRect();
    return left >= 0 && right <= innerWidth;
  };
  await part({ title: 'the year at 1280 px', options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    const { page } = await open(context, '/');
    const last = page.locator('button.blossom').last();
    check('/ carries the year with the scroll (M3)', await page.evaluate(() => document.documentElement.classList.contains('glide')));
    check('/ starts the year from its beginning (M3)', !(await last.evaluate(inView)) && await page.evaluate(() => Math.abs(document.querySelector('.track').getBoundingClientRect().left) < 1));
    await last.focus();
    await page.waitForTimeout(100);
    check('/ brings a focused flower into view (M3)', await last.evaluate(inView));
    for (const day of ['2026-06-15', '2027-01-01', '2027-02-28']) {
      await page.clock.setFixedTime(new Date(`${day}T12:00:00`));
      await page.goto(`${origin}/?${day}#today`);
      await page.waitForTimeout(100);
      const line = await page.locator('.now span').boundingBox();
      check(`/#today shows the line of today on ${day} (M3)`, line.x >= 0 && line.x + line.width <= 1280 && line.y > 0 && line.y + line.height <= 900, JSON.stringify(line));
    }
  });
  // Every flower reached with Tab, from both sides, is whole in the window and not under the menu.
  for (const [width, height] of [[1280, 900], [1440, 780]]) {
    for (const [key, from, way] of [['Tab', '.ways a >> nth=-1', 'forwards'], ['Shift+Tab', '#on-web', 'backwards']]) {
      await part({ title: `Tab ${way} at ${width}×${height}`, options: { viewport: { width, height } } }, async (context) => {
        const { page } = await open(context, '/');
        await page.addStyleTag({ content: 'html { scroll-behavior: auto !important; }' });
        await page.locator(from).focus();
        const [met, away] = [new Set(), []];
        for (let press = 0; press < 30 && met.size < 24; press += 1) {
          await page.keyboard.press(key);
          const at = await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => {
            const element = document.activeElement;
            const { left, right, top, bottom } = element.getBoundingClientRect();
            const menu = document.querySelector('header.top').getBoundingClientRect().bottom;
            done(element.matches('.blossom') ? { name: element.textContent.trim(), whole: left >= 0 && right <= innerWidth && top >= menu - 1 && bottom <= innerHeight + 1, box: [left, right, top, bottom].map(Math.round) } : null);
          }))));
          if (!at) continue;
          met.add(at.name);
          if (!at.whole) away.push(`${at.name} ${at.box}`);
        }
        check(`/ shows every flower whole with ${key} at ${width}×${height} (M3)`, met.size === 24 && away.length === 0, `${met.size} met, ${away.slice(0, 3).join(' | ')}`);
      });
    }
  }
  // Zoomed in, or in a lower window, the page's scroll lets the year go, and takes it back after.
  await part({ title: 'the year after a resize', options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    const { page, errors } = await open(context, '/');
    await page.addStyleTag({ content: 'html { scroll-behavior: auto !important; }' });
    const state = () => page.evaluate(() => {
      const [run, view, track] = ['.run', '.view', '.track'].map((name) => document.querySelector(name));
      return { glide: document.documentElement.classList.contains('glide'), at: -track.getBoundingClientRect().left / (track.offsetWidth - view.clientWidth), reach: run.offsetHeight >= track.offsetHeight && (getComputedStyle(view).overflowX === 'auto' || track.offsetHeight <= innerHeight) };
    });
    await page.evaluate(() => scrollTo(0, 0.5 * (document.querySelector('.run').offsetHeight - innerHeight)));
    await page.waitForTimeout(100);
    for (const [width, height, glide] of [[640, 450, false], [1280, 900, true], [1280, 480, false], [1280, 900, true]]) {
      await page.setViewportSize({ width, height });
      await page.waitForTimeout(150);
      const now = await state();
      check(`/ ${glide ? 'carries' : 'lets go of'} the year at ${width}×${height} after a resize (M3)`, now.glide === glide && now.reach && Math.abs(now.at - 0.5) < 0.03, JSON.stringify(now));
    }
    check('/ has no errors after a resize (C3)', errors.length === 0, errors.join(' | '));
  });
  // L5: the manual on paper goes past the year.
  await part({ title: 'the printed manual', options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    const { page } = await open(context, '/');
    const pages = (await page.pdf({ preferCSSPageSize: true })).toString('latin1').match(/\/Type \/Page\b/g).length;
    check('/ prints the whole manual (L5)', pages >= 4 && pages <= 10, `${pages} pages`);
  });
  for (const [name, options] of [['without JavaScript', { javaScriptEnabled: false }], ['with reduced motion', { reducedMotion: 'reduce' }]]) {
    await part({ title: `the year ${name}`, options: { viewport: { width: 1280, height: 900 }, ...options } }, async (context) => {
      const { page } = await open(context, '/');
      const last = page.locator('button.blossom').last();
      await last.scrollIntoViewIfNeeded();
      const box = await last.boundingBox();
      check(`/ ${name} scrolls the year sideways (M3)`, box.x >= 0 && box.x + box.width <= 1280, JSON.stringify(box));
      check(`/ ${name} does not scroll the page sideways (L1)`, !(await page.locator('html').evaluate((html) => html.scrollWidth > html.clientWidth).catch(() => false)));
    });
  }

  // Nothing stands on a text, at any size: the flower and the title have a place each, and in the
  // year neither a flower, nor another text, nor the line of today, nor the menu meets a name.
  const collisions = () => {
    const view = document.querySelector('.view');
    const box = (element) => element.getBoundingClientRect();
    const left = box(document.querySelector('.track')).left;
    const top = box(view).top;
    // The words themselves, line by line: a paragraph's box is wider than its words, and a line's
    // box is taller than its letters, which go from the top of the ascenders to the descenders
    // (in Shippori Antique 0.36 em under the top of the box, and 0.07 over its bottom).
    const lettersOf = (element) => {
      const lines = [];
      const texts = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
      while (texts.nextNode()) {
        const text = texts.currentNode;
        if (element.matches('h1') && text.parentElement.matches('strong')) continue;
        const style = getComputedStyle(text.parentElement);
        const em = style.fontFamily.includes('Shippori') ? parseFloat(style.fontSize) : 0;
        const range = document.createRange();
        range.selectNodeContents(text);
        for (const { left, right, top, bottom, width } of range.getClientRects()) {
          // "HiraHira" has no descender: its letters end on the line.
          if (width > 0) lines.push({ left, right, top: top + 0.36 * em, bottom: bottom - (element.matches('strong') ? 0.27 : 0.07) * em });
        }
      }
      return lines;
    };
    const words = [...document.querySelectorAll('.hero :is(h1 strong, h1, .lead, .button, .ways span, .meta), .part :is(h2, .head p, .name), .months li, .now span')].map((element) => {
      return [element, element.matches('.button, .now span, .name') ? [box(element)] : lettersOf(element)];
    });
    const things = [...document.querySelectorAll('.hero .flower > img, .blossom > :is(img, svg), .now i, .wind')].map((element) => [element, [box(element)]]);
    const name = (element) => `${element.tagName}.${element.getAttribute('class') ?? ''} "${element.textContent.trim().slice(0, 18)}"`;
    const found = [];
    const meet = (one, two) => Math.min(one.right, two.right) - Math.max(one.left, two.left) > 1 && Math.min(one.bottom, two.bottom) - Math.max(one.top, two.top) > 1;
    words.forEach(([element, lines], index) => {
      for (const [other, boxes] of [...words.slice(index + 1), ...things]) {
        if (other.matches('.now i') && element.closest('.now')) continue;
        if (lines.some((line) => boxes.some((one) => meet(line, one)))) found.push(`${name(element)} meets ${name(other)}`);
      }
      const part = element.closest('.part');
      if (part && lines.some((line) => line.right > box(part).right + 1 || line.left < box(part).left - 1)) found.push(`${name(element)} leaves its season`);
      if (lines.some((line) => line.top - top < box(document.querySelector('header.top')).height)) found.push(`${name(element)} is under the menu`);
      if (lines.some((line) => line.bottom - top > view.clientHeight + 1 || line.left < left)) found.push(`${name(element)} is cut`);
    });
    const menu = box(document.querySelector('header.top'));
    if (menu.left > 0 || menu.right < document.documentElement.clientWidth) found.push('the menu does not go from side to side');
    const flower = box(document.querySelector('.hero .flower'));
    if (Math.min(flower.width, flower.height) < 100) found.push(`the flower has ${flower.width}×${flower.height}`);
    return found;
  };
  const SIZES = [[320, 480], [360, 640], [390, 844], [430, 560], [720, 560], [768, 1024], [844, 390], [1024, 768], [1280, 560], [1280, 900], [1440, 900], [1440, 1300], [1920, 700], [1920, 1080], [2560, 1300]];
  for (const group of [0, 1, 2]) await Promise.all(SIZES.filter((_, index) => index % 3 === group).map(([width, height]) => part({ title: `overlaps at ${width}×${height}`, options: { viewport: { width, height } } }, async (context) => {
    // Today moves through the year: its line is tried in every season, and at the end of the year.
    const page = await context.newPage();
    for (const day of ['2026-03-01', '2026-07-20', '2026-10-31', '2026-12-27', '2027-02-28']) {
      await page.clock.setFixedTime(new Date(`${day}T12:00:00`));
      await page.goto(`${origin}/`, { waitUntil: 'domcontentloaded' });
      await page.evaluate(() => document.fonts.ready);
      const found = await page.evaluate(collisions);
      check(`/ at ${width}×${height} on ${day} has nothing over its texts (L6)`, found.length === 0, found.slice(0, 4).join(' | '));
    }
  })));

  // The same with letters twice as big, chosen in the browser's settings.
  const large = await chromium.launch({ args: ['--blink-settings=defaultFontSize=32'] });
  try {
    await Promise.all([[390, 844], [1024, 768], [1280, 800], [1440, 1200], [1920, 1080]].map(async ([width, height]) => {
      const page = await large.newPage({ viewport: { width, height } });
      await page.goto(`${origin}/`);
      await page.evaluate(() => document.fonts.ready);
      const found = await page.evaluate(collisions);
      check(`/ at ${width}×${height} with 32 px letters has nothing over its texts (L6)`, found.length === 0, found.slice(0, 4).join(' | '));
    }));
  } finally {
    await large.close();
  }

  // The pages of the flowers: the Japanese name, the words and the menu have a place each.
  const flowerPages = await (async () => {
    const page = await browser.newPage();
    await page.goto(`${origin}/`);
    const all = await page.locator('#flowers .index a').evaluateAll((links) => links.map((link) => link.getAttribute('href')));
    await page.close();
    return all;
  })();
  check('/ links to the 24 flower pages', flowerPages.length === 24, String(flowerPages.length));
  await Promise.all([[1280, 720], [1366, 768], [768, 1024], [390, 844]].map(([width, height]) => part({ title: `the flower pages at ${width}×${height}`, options: { viewport: { width, height } } }, async (context) => {
    const page = await context.newPage();
    const found = [];
    for (const path of flowerPages) {
      await page.goto(`${origin}${path}`, { waitUntil: 'domcontentloaded' });
      await page.evaluate(() => document.fonts.ready);
      found.push(...await page.evaluate((path) => {
        const boxes = [...document.querySelectorAll('header.top, .plate > .kanji, .plate h1, .plate .words > :not(h1)')].map((element) => {
          const range = document.createRange();
          range.selectNodeContents(element);
          const { left, right, top, bottom } = (element.matches('header') ? element : range).getBoundingClientRect();
          // The top of the title's box is empty: its letters begin 0.36 em lower.
          const em = element.matches('h1') ? parseFloat(getComputedStyle(element).fontSize) : 0;
          return [element.className || element.tagName, left, right, top + 0.36 * em, bottom - 0.07 * em];
        });
        const edge = innerWidth > 760 ? document.querySelector('.plate > img').getBoundingClientRect().left : innerWidth;
        const met = boxes.filter(([, , right], index) => index > 0 && right > edge + 1).map(([name]) => `${path}: ${name} goes under the flower`);
        boxes.forEach((one, index) => boxes.slice(index + 1).forEach((two) => {
          if (Math.min(one[2], two[2]) - Math.max(one[1], two[1]) > 1 && Math.min(one[4], two[4]) - Math.max(one[3], two[3]) > 1) met.push(`${path}: ${one[0]} meets ${two[0]}`);
        }));
        return met;
      }, path));
    }
    check(`the flower pages at ${width}×${height} have nothing over their texts (L6)`, found.length === 0, `${found.length}: ${found.slice(0, 4).join(' | ')}`);
  })));

  // The names against what is really drawn behind them: the page is photographed without its words,
  // in several places of the year, and the worst pixel behind each name still has AA contrast.
  await part({ title: 'names over the drawing', options: { viewport: { width: 1280, height: 800 } } }, async (context) => {
    const page = await context.newPage();
    await page.goto(`${origin}/`);
    await page.addStyleTag({ content: 'html { scroll-behavior: auto !important; } .bare :is(.name, .months li, .part h2, .head p, .now span, .hero :is(h1, p, a, span)) { color: transparent !important; }' });
    for (const place of [0, 0.12, 0.3, 0.47, 0.63, 0.8, 1]) {
      await page.evaluate((place) => {
        document.documentElement.classList.remove('bare');
        scrollTo(0, place * (document.querySelector('.run').offsetHeight - innerHeight));
      }, place);
      await page.waitForTimeout(250);
      const names = await page.evaluate(() => {
        const names = [...document.querySelectorAll('.name, .months li, .part h2, .head p, .now span, .hero :is(h1 strong, .lead, .meta)')].flatMap((element) => {
          const range = document.createRange();
          range.selectNodeContents(element);
          const { left, top, width, height } = range.getBoundingClientRect();
          const menu = document.querySelector('header.top').getBoundingClientRect();
          return left < 0 || left + width > innerWidth || (top < menu.bottom && left + width > menu.left) ? [] : [{ text: element.textContent.trim().slice(0, 20), colour: getComputedStyle(element).color, large: parseFloat(getComputedStyle(element).fontSize) >= 24, box: [left, top, width, height] }];
        });
        document.documentElement.classList.add('bare');
        return names;
      });
      const picture = (await page.screenshot()).toString('base64');
      const worst = await page.evaluate(async ({ names, picture }) => {
        const image = new Image();
        image.src = `data:image/png;base64,${picture}`;
        await image.decode();
        const pen = new OffscreenCanvas(image.width, image.height).getContext('2d', { willReadFrequently: true });
        const light = (r, g, b) => [r, g, b].map((part) => (part / 255 <= 0.04045 ? part / 255 / 12.92 : ((part / 255 + 0.055) / 1.055) ** 2.4)).reduce((sum, part, index) => sum + part * [0.2126, 0.7152, 0.0722][index], 0);
        return names.flatMap(({ text, colour, large, box }) => {
          pen.fillStyle = colour;
          pen.fillRect(0, 0, 1, 1);
          const ink = light(...pen.getImageData(0, 0, 1, 1).data);
          pen.drawImage(image, 0, 0);
          const { data } = pen.getImageData(...box.map(Math.round));
          let least = 21;
          for (let at = 0; at < data.length; at += 4) {
            const ground = light(data[at], data[at + 1], data[at + 2]);
            least = Math.min(least, (Math.max(ink, ground) + 0.05) / (Math.min(ink, ground) + 0.05));
          }
          return least < (large ? 3 : 4.5) ? [`${text} ${least.toFixed(2)}`] : [];
        });
      }, { names, picture });
      check(`/ at ${place} of the year shows ${names.length} texts, all legible (A2)`, names.length > 3 && worst.length === 0, worst.join(' | '));
    }
  });

  // The anchors of the menu leave the heading in sight, under the menu.
  for (const [name, options] of [['1280 px', { viewport: { width: 1280, height: 900 } }], ['390 px', phone]]) {
    await part({ title: `the anchors at ${name}`, options }, async (context) => {
      const { page } = await open(context, '/');
      await page.addStyleTag({ content: 'html { scroll-behavior: auto !important; }' });
      for (const anchor of ['versions', 'how-to-play', 'pond', 'seasons', 'flowers', 'faq', 'statistics']) {
        const [menu, section, heading] = await page.evaluate((anchor) => {
          location.hash = anchor;
          const top = (selector) => document.querySelector(selector).getBoundingClientRect();
          return [top('header.top').bottom, top(`#${anchor}`).top, top(`#${anchor} h2`).top];
        }, anchor);
        check(`/#${anchor} opens right under the menu at ${name} (L7)`, Math.abs(section - menu) < 2 && heading > menu, `${menu} ${section} ${heading}`);
      }
    });
  }

  // The switch of the machines, by keyboard and without JavaScript.
  for (const javaScriptEnabled of [true, false]) {
    await part({ title: `the machines, JavaScript ${javaScriptEnabled}`, options: { viewport: { width: 1280, height: 900 }, javaScriptEnabled } }, async (context) => {
      const { page } = await open(context, '/');
      await page.locator('#on-web').focus();
      for (const [machine, way] of [['web', '/play'], ['mac', '/play'], ['amiga', 'https://amiga.hirahira.keepcalm.fun/play'], ['msx', 'https://msx.hirahira.keepcalm.fun/play']]) {
        const shown = await page.locator('.switch article').evaluateAll((all) => all.filter((one) => getComputedStyle(one).display !== 'none').map((one) => one.className)).catch(() => []);
        check(`/ shows only the ${machine} version, JavaScript ${javaScriptEnabled}`, shown.join() === machine, shown.join());
        check(`/ leads to the ${machine} version`, await page.locator(`.switch .${machine} a.button[href="${way}"]`).isVisible());
        await page.keyboard.press('ArrowRight');
      }
    });
  }
  // M3: at the first scroll the flowers still to come become drawings, and open.
  await part({ title: 'the flowers open', options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    const { page, errors } = await open(context, '/');
    const drawings = () => page.locator('.blossom > svg').count();
    check('/ has only images before the first scroll (P6b)', (await drawings()) === 0);
    await page.mouse.wheel(0, 200);
    await page.waitForFunction(() => document.querySelectorAll('.blossom > svg').length > 20);
    const shut = () => page.locator('.blossom > svg').last().evaluate((svg) => Number(getComputedStyle(svg.querySelector('g[style]')).scale));
    check('/ keeps the last flower shut at the start of the year (M3)', (await shut()) < 0.2, String(await shut()));
    await page.locator('button.blossom').last().focus();
    await page.waitForTimeout(150);
    await page.evaluate(() => { document.documentElement.style.scrollBehavior = 'auto'; scrollTo(0, document.querySelector('.run').offsetHeight - innerHeight); });
    await page.waitForTimeout(150);
    check('/ opens the last flower by the end of the year (M3)', (await page.locator('.blossom > svg').last().evaluate((svg) => getComputedStyle(svg.querySelector('g[style]')).scale)).match(/^(1|none)$/) !== null);
    check('/ has no errors with the flowers open (C3)', errors.length === 0, errors.join(' | '));
  });
  // The last flower of the year is the one furthest along it, not the last of the list.
  for (const [name, options] of [['1280 px', { viewport: { width: 1280, height: 900 } }], ['1920 px', { viewport: { width: 1920, height: 950 } }], ['390 px', phone]]) {
    await part({ title: `the end of the year at ${name}`, options }, async (context) => {
      const { page } = await open(context, '/');
      await page.addStyleTag({ content: 'html { scroll-behavior: auto !important; }' });
      const go = (share) => page.evaluate((share) => {
        const [run, view] = ['.run', '.view'].map((name) => document.querySelector(name));
        if (document.documentElement.classList.contains('glide')) scrollTo(0, share * (run.offsetHeight - innerHeight));
        else view.scrollLeft = share * (view.scrollWidth - view.clientWidth);
      }, share);
      await go(0.02);
      await page.waitForFunction(() => document.querySelectorAll('.blossom > svg').length > 20);
      await go(1);
      await page.waitForTimeout(200);
      const shut = await page.evaluate(() => {
        const last = [...document.querySelectorAll('.blossom')].sort((one, two) => two.getBoundingClientRect().left - one.getBoundingClientRect().left)[0];
        const petals = [...last.querySelectorAll('g[style]')].map((petal) => getComputedStyle(petal).scale);
        return `${last.textContent.trim()}: ${petals.length} petals, ${petals.filter((scale) => !/^(1|none)$/.test(scale)).length} shut`;
      });
      check(`/ opens the last flower of the year by its end at ${name} (M3)`, /: [1-9]\d* petals, 0 shut$/.test(shut), shut);
    });
  }

  // A2: the contrast of every text with the ground behind it, and the flowers' pages.
  const faint = () => {
    const pen = new OffscreenCanvas(1, 1).getContext('2d', { willReadFrequently: true });
    const rgba = (colour) => {
      pen.clearRect(0, 0, 1, 1);
      pen.fillStyle = colour;
      pen.fillRect(0, 0, 1, 1);
      return pen.getImageData(0, 0, 1, 1).data;
    };
    const light = ([...parts]) => {
      const [r, g, b] = parts.map((part) => (part / 255 <= 0.04045 ? part / 255 / 12.92 : ((part / 255 + 0.055) / 1.055) ** 2.4));
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const found = [];
    for (const element of document.querySelectorAll('body *')) {
      if (element.closest('[aria-hidden], script, style') || ![...element.childNodes].some((node) => node.nodeType === 3 && node.data.trim())) continue;
      const style = getComputedStyle(element);
      let ground = element;
      while (ground && rgba(getComputedStyle(ground).backgroundColor)[3] === 0) ground = ground.parentElement;
      const [one, two] = [style.color, ground ? getComputedStyle(ground).backgroundColor : 'white'].map((colour) => light(rgba(colour)));
      const ratio = (Math.max(one, two) + 0.05) / (Math.min(one, two) + 0.05);
      const size = parseFloat(style.fontSize);
      if (ratio < (size >= 24 ? 3 : 4.5)) found.push(`${element.tagName} "${element.textContent.trim().slice(0, 30)}" ${ratio.toFixed(2)}`);
    }
    return found;
  };
  await part({ title: 'contrast and the flowers', options: phone }, async (context) => {
    for (const path of ['/', '/flowers/sakura', '/flowers/hasu', '/flowers/kiku', '/flowers/ryu-no-tama']) {
      const { page, errors, response } = await open(context, path);
      check(`${path} answers 200`, response.status() === 200, String(response.status()));
      const found = await page.evaluate(faint);
      check(`${path} has AA contrast (A2)`, found.length === 0, found.slice(0, 5).join(' | '));
      check(`${path} does not scroll sideways at 390 px (L1)`, !(await overflows(page)));
      // The font has every character of the headings: scripts/site-fonts.sh cuts it to them.
      const session = await context.newCDPSession(page);
      await session.send('DOM.enable');
      await session.send('CSS.enable');
      const { root } = await session.send('DOM.getDocument');
      const { nodeIds } = await session.send('DOM.querySelectorAll', { nodeId: root.nodeId, selector: 'h1, h2, h3, .kanji, button.blossom .name' });
      const strangers = new Set();
      for (const nodeId of nodeIds) {
        const { fonts } = await session.send('CSS.getPlatformFontsForNode', { nodeId });
        for (const font of fonts) if (!font.isCustomFont) strangers.add(font.familyName);
      }
      check(`${path} writes its headings in the site's font (P7)`, strangers.size === 0, [...strangers].join(', '));
      const shape = await structure(page);
      check(`${path} has one <h1>, no skipped heading level and the landmarks (A3, A4)`, shape.h1 === 1 && !shape.skipped && shape.landmarks, JSON.stringify(shape));
      check(`${path} has no console or script errors (C3)`, errors.length === 0, errors.join(' | '));
      await page.close();
    }
  });

  // M1: with reduced motion nothing animates, not even while scrolling.
  await part({ title: '/ with reduced motion', options: { viewport: { width: 1280, height: 900 }, reducedMotion: 'reduce' } }, async (context) => {
    const { page } = await open(context, '/');
    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight / 2));
    const running = await page.evaluate(() => document.getAnimations().length);
    const smooth = await page.evaluate(() => getComputedStyle(document.documentElement).scrollBehavior);
    check('/ with reduced motion runs no animation (M1)', running === 0, `${running} animations`);
    check('/ with reduced motion does not scroll smoothly (M1, M2)', smooth !== 'smooth', smooth);
  });

  // The game page without WebGPU: the card, the way to /status, and no game code downloaded.
  await part({ title: '/play without WebGPU', options: { viewport: { width: 390, height: 844 } } }, async (context) => {
    await context.addInitScript(() => {
      Object.defineProperty(Navigator.prototype, 'gpu', { get: () => undefined, configurable: true });
    });
    const requests = [];
    context.on('request', (request) => requests.push(new URL(request.url()).pathname));
    const { page, errors, response } = await open(context, '/play');
    check('/play answers 200', response.status() === 200, String(response.status()));
    await page.waitForSelector('#unsupported:not([hidden])', { timeout: 5000 }).catch(() => {});
    check('/play without WebGPU shows the card (C4)', await page.isVisible('#unsupported'));
    check('/play without WebGPU links to /status (C4)', await page.isVisible('#unsupported a[href="/status"]'));
    check(
      '/play without WebGPU downloads no game code (P13)',
      !requests.some((path) => /hirahira(_bg)?\.(js|wasm)$/.test(path)),
      requests.join(' '),
    );
    check('/play has no console or script errors (C3)', errors.length === 0, errors.join(' | '));
    await page.click('#unsupported a[href="/status"]');
    await page.waitForURL(`${origin}/status`);
    check('/play card leads to /status', new URL(page.url()).pathname === '/status');
  });

  // The status page fills in every check, whatever this browser has.
  for (const gpu of [true, false]) {
    const label = gpu ? '/status' : '/status without WebGPU';
    await part({ title: label, options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    if (!gpu) {
      await context.addInitScript(() => {
        Object.defineProperty(Navigator.prototype, 'gpu', { get: () => undefined, configurable: true });
      });
    }
    const { page, errors, response } = await open(context, '/status');
    check(`${label} answers 200`, response.status() === 200, String(response.status()));
    await page.waitForSelector('html[data-checked]', { timeout: 15000 }).catch(() => {});
    const state = await page.evaluate(() => ({
      rows: [...document.querySelectorAll('[data-check]')].map((row) => `${row.dataset.check}=${row.dataset.state}`),
      verdict: document.querySelector('.verdict').dataset.verdict,
      webgpu: document.querySelector('[data-check="webgpu"]').dataset.state,
    }));
    check(`${label} fills in every check (C5)`, state.rows.length > 0 && state.rows.every((row) => !row.endsWith('=checking')), state.rows.join(' '));
    check(`${label} gives a verdict (C5)`, state.verdict !== 'checking', state.verdict);
    if (!gpu) {
      check(`${label} says WebGPU is missing and the game cannot start`, state.webgpu === 'missing' && state.verdict === 'missing', JSON.stringify(state));
    }
    const shape = await structure(page);
    check(`${label} has one <h1>, no skipped level and the landmarks (A3, A4)`, shape.h1 === 1 && !shape.skipped && shape.landmarks, JSON.stringify(shape));
    if (gpu) await skipLink(page, label);
    check(`${label} has no console or script errors (C3)`, errors.length === 0, errors.join(' | '));
    });
  }

  // An unknown path: the empty pond, with status 404 and a way home.
  await part({ title: 'an unknown path', options: { viewport: { width: 390, height: 844 } } }, async (context) => {
    const { page, errors, response } = await open(context, '/no/such/page');
    check('an unknown path answers 404 (S4)', response.status() === 404, String(response.status()));
    check('an unknown path shows the empty pond', (await page.textContent('h1')).includes('empty pond'));
    check('the empty pond leads home', await page.isVisible('main a[href="/"]'));
    check('the empty pond does not scroll sideways at 390 px (L1)', !(await overflows(page)));
    const shape = await structure(page);
    check('the empty pond has one <h1> and the landmarks (A3, A4)', shape.h1 === 1 && shape.landmarks, JSON.stringify(shape));
    await skipLink(page, 'the empty pond');
    check('the empty pond has no console or script errors (C3)', errors.length === 0, errors.join(' | '));
  });
  // The Amiga and the MSX sites (sections 5 and 6 of the plan): the same floor, on their own origins.
  const others = [
    { name: 'Amiga', at: amigaOrigin, files: ['/disks/hirahira.adf', '/disks/hirahira-extra.adf'], button: '/play', missing: 'Please insert volume' },
    { name: 'MSX', at: msxOrigin, files: ['/rom/hirahira.rom'], button: '/play', missing: 'File not found' },
  ];
  for (const { name, at, files, button, missing } of others) {
    origin = at;
    await part({ title: `${name} / at 1280 px`, options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
      const { page, errors, response } = await open(context, '/');
      check(`${name} / answers 200`, response.status() === 200, String(response.status()));
      const shape = await structure(page);
      check(`${name} / has one <h1> and no skipped heading level (A3)`, shape.h1 === 1 && !shape.skipped, JSON.stringify(shape));
      check(`${name} / has the landmarks (A4)`, shape.landmarks && shape.mains === 1);
      check(`${name} / does not scroll sideways at 1280 px (L1)`, !(await overflows(page)));
      const images = await page.evaluate(() => {
        const all = [...document.querySelectorAll('main img')];
        const hero = document.querySelector('.hero img');
        return {
          hero: hero?.getAttribute('fetchpriority') === 'high' && !hero.hasAttribute('loading'),
          lazy: all.filter((image) => image !== hero).every((image) => image.loading === 'lazy'),
          sized: all.every((image) => image.getAttribute('width') && image.getAttribute('height')),
          alt: all.every((image) => image.getAttribute('alt')),
        };
      });
      check(`${name} / loads the hero first and every other image lazily (P10)`, images.hero && images.lazy, JSON.stringify(images));
      check(`${name} / gives every image its size and a description (P11, A5)`, images.sized && images.alt, JSON.stringify(images));
      for (const file of files) {
        check(`${name} / offers ${file} for download`, (await page.locator(`a[href="${file}"][download]`).count()) === 1);
      }
      check(`${name} / links to ${button} from the header`, (await page.locator(`header .wrap > a[href="${button}"]`).count()) === 1);
      check(`${name} / links back to the main site`, (await page.locator('main a[href="https://hirahira.keepcalm.fun/"]').count()) > 0);
      await skipLink(page, `${name} /`);
      check(`${name} / has no console or script errors (C3)`, errors.length === 0, errors.join(' | '));
    });

    await part({ title: `${name} / at 390 px`, options: phone }, async (context) => {
      const { page, errors } = await open(context, '/');
      check(`${name} / does not scroll sideways at 390 px (L1)`, !(await overflows(page)));
      const button = page.locator('.menu-button');
      check(`${name} / shows the menu button at 390 px (L2)`, await button.isVisible());
      await button.focus();
      await page.keyboard.press('Enter');
      check(`${name} / opens the phone menu with Enter (K3)`, await page.isVisible('#site-menu a[href="/#download"]'));
      await page.keyboard.press('Escape');
      check(`${name} / closes the phone menu with Esc (K3)`, !(await page.isVisible('#site-menu a[href="/#download"]')));
      check(`${name} / at 390 px has no console or script errors (C3)`, errors.length === 0, errors.join(' | '));
    });

    await part({ title: `${name} / with reduced motion`, options: { viewport: { width: 1280, height: 900 }, reducedMotion: 'reduce' } }, async (context) => {
      const { page } = await open(context, '/');
      await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight / 2));
      const running = await page.evaluate(() => document.getAnimations().length);
      check(`${name} / with reduced motion runs no animation (M1)`, running === 0, `${running} animations`);
    });

    await part({ title: `${name} unknown path`, options: { viewport: { width: 390, height: 844 } } }, async (context) => {
      const { page, errors, response } = await open(context, '/no/such/page');
      check(`${name}: an unknown path answers 404 (S4)`, response.status() === 404, String(response.status()));
      check(`${name}: an unknown path says so`, (await page.textContent('h1')).includes(missing));
      check(`${name}: the page for it leads home`, await page.isVisible('main a[href="/"]'));
      check(`${name}: the page for it does not scroll sideways at 390 px (L1)`, !(await overflows(page)));
      await skipLink(page, `${name}: the page for it`);
      check(`${name}: the page for it has no console or script errors (C3)`, errors.length === 0, errors.join(' | '));
    });
  }

  // The player pages: their frames hold the emulators' pages, which the CI builds and checks on their
  // own (Copperline's tools/check-web-kit.mjs, web/smoke/msx-player.mjs); here a stand-in answers.
  for (const [name, at, player] of [['Amiga', amigaOrigin, '/player/hirahira.html'], ['MSX', msxOrigin, '/player/index.html']]) {
    origin = at;
    await part({ title: `${name} /play`, options: { viewport: { width: 390, height: 844 } } }, async (context) => {
      await context.route(`**${player}`, (route) =>
        route.fulfill({ contentType: 'text/html', body: '<!DOCTYPE html><title>player</title><p>player</p>' }));
      const { page, errors, response } = await open(context, '/play');
      check(`${name} /play answers 200`, response.status() === 200, String(response.status()));
      const frame = page.locator(`iframe[src="${player}"]`);
      check(`${name} /play frames the player, with a title`, (await frame.count()) === 1 && Boolean(await frame.getAttribute('title')));
      const shape = await structure(page);
      check(`${name} /play has one <h1>, no skipped level and the landmarks (A3, A4)`, shape.h1 === 1 && !shape.skipped && shape.landmarks, JSON.stringify(shape));
      check(`${name} /play does not scroll sideways at 390 px (L1)`, !(await overflows(page)));
      check(`${name} /play has no console or script errors (C3)`, errors.length === 0, errors.join(' | '));
    });
  }
} finally {
  await browser.close();
  server.close();
  amigaServer.close();
  msxServer.close();
}

const seconds = ((performance.now() - started) / 1000).toFixed(1);
for (const failure of failures) console.error(`FAIL ${failure}`);
console.log(`${passed} passed, ${failures.length} failed in ${seconds} s`);
process.exitCode = failures.length ? 1 : 0;
