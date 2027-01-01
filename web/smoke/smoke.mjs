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
  const pagesOf = { [mainOrigin]: ['/', '/flowers/shumeigiku', '/app', '/statistics', '/status', '/nowhere'], [amigaOrigin]: ['/', '/play', '/nowhere'], [msxOrigin]: ['/', '/play', '/ja/', '/ja/play', '/nowhere'] };
  const site = (at) => ({ [mainOrigin]: '', [amigaOrigin]: 'Amiga ', [msxOrigin]: 'MSX ' })[at];
  // The emulators' pages are not here: a stand-in answers.
  const still = (context) => context.route(/\/player\//, (route) => route.fulfill({ contentType: 'text/html', body: '<!DOCTYPE html><title>player</title><p>player</p>' }));
  // The landing page, at 1280 px.
  await part({ title: '/ at 1280 px', options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    const { page, errors, response } = await open(context, '/');
    check('/ answers 200', response.status() === 200, String(response.status()));
    const shape = await structure(page);
    check('/ has one <h1> and no skipped heading level (A3)', shape.h1 === 1 && !shape.skipped, JSON.stringify(shape));
    check('/ has the landmarks (A4)', shape.landmarks && shape.mains === 1);
    check('/ does not scroll sideways at 1280 px (L1)', !(await overflows(page)));
    check('/ shows the six plates in the bar at 1280 px', (await page.locator('header .numerals a:visible').count()) === 6);
    const images = await page.evaluate(() => {
      const all = [...document.querySelectorAll('main img')];
      const hero = document.querySelector('.cover img');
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
    const blossom = page.locator('.cal button.row').first();
    await blossom.focus();
    await page.keyboard.press('Enter');
    const card = page.locator('.card:popover-open');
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
    check('/ hides the links behind the menu button at 390 px (L2)', !(await page.isVisible('#site-menu a[href="/#year"]')));
    const button = page.locator('.menu-button');
    check('/ shows the menu button at 390 px (L2)', await button.isVisible());
    const target = await button.boundingBox();
    check('/ menu button is at least 44 px tall (L3)', target && target.height >= 44, JSON.stringify(target));
    await button.focus();
    await page.keyboard.press('Enter');
    check('/ opens the phone menu with Enter (K3)', await page.isVisible('#site-menu a[href="/#year"]'));
    await page.keyboard.press('Escape');
    check('/ closes the phone menu with Esc (K3)', !(await page.isVisible('#site-menu a[href="/#year"]')));
    check('/ gives the focus back to the menu button (K3)', await button.evaluate((element) => element === document.activeElement));
    await button.click();
    await page.click('#site-menu a[href="/#year"]');
    check('/ closes the phone menu when a link is followed', !(await page.isVisible('#site-menu a[href="/#year"]')));
    check('/ at 390 px has no console or script errors (C3)', errors.length === 0, errors.join(' | '));
  });

  // ADR 0051, the atlas. The first load without the pictures of the game, and what moves while it
  // arrives (P3, P6b).
  for (const at of [mainOrigin, amigaOrigin, msxOrigin]) for (const [name, options] of [['1440 px', { viewport: { width: 1440, height: 900 } }], ['800 px', { viewport: { width: 800, height: 1100 } }], ['390 px', phone]]) {
    await part({ title: `${site(at)}/ first load at ${name}`, options }, async (context) => {
      const page = await context.newPage();
      const session = await context.newCDPSession(page);
      // The supplements are short: the browser also asks at once for the captures of the seasons, below.
      const most = at === mainOrigin ? 120 : 280;
      let [bytes, cover] = [0, 0];
      const pictures = new Set();
      await session.send('Network.enable');
      session.on('Network.responseReceived', ({ requestId, response }) => { if (/\.(webp|avif)/.test(response.url)) pictures.add(requestId); });
      session.on('Network.loadingFinished', ({ requestId, encodedDataLength }) => { if (pictures.has(requestId)) cover += encodedDataLength; else bytes += encodedDataLength; });
      await page.addInitScript(() => {
        window.shift = 0;
        new PerformanceObserver((list) => list.getEntries().forEach(({ value }) => { window.shift += value; })).observe({ type: 'layout-shift', buffered: true });
      });
      await page.goto(`${at}/`, { waitUntil: 'networkidle' });
      check(`${site(at)}/ first loads within 100 KB at ${name}, without the pictures (P6b)`, bytes > 0 && bytes <= 100 * 1024, `${(bytes / 1024).toFixed(1)} KB`);
      check(`${site(at)}/ first loads within ${most} KB of pictures at ${name} (P6b)`, cover > 0 && cover <= most * 1024, `${(cover / 1024).toFixed(1)} KB`);
      const shift = await page.evaluate(() => window.shift);
      check(`${site(at)}/ does not move while it loads at ${name} (P3)`, shift < 0.01, String(shift));
    });
  }

  // L1, L6: at every size nothing is cut by the window and no text stands on another. The words are
  // measured line by line, without the space over and under the letters.
  const untidy = () => {
    const [width, found] = [document.documentElement.clientWidth, []];
    const scroll = document.documentElement.scrollWidth - width;
    if (scroll > 0) found.push(`the page is ${scroll} px too wide`);
    for (const part of document.querySelectorAll('header.top, .cover, main > section, main > nav, footer')) {
      const lines = [];
      const texts = document.createTreeWalker(part, NodeFilter.SHOW_TEXT);
      while (texts.nextNode()) {
        const text = texts.currentNode;
        const element = text.parentElement;
        if (!text.data.trim() || !element.checkVisibility({ visibilityProperty: true }) || element.closest('[popover], legend, math, script, svg')) continue;
        const range = document.createRange();
        range.selectNodeContents(text);
        const letters = parseFloat(getComputedStyle(element).fontSize) * 0.33;
        for (const { left, right, top, bottom, width: long } of range.getClientRects()) {
          if (long > 1) lines.push({ text, left, right, top: (top + bottom) / 2 - letters, bottom: (top + bottom) / 2 + letters });
        }
      }
      lines.forEach((one, index) => {
        const words = one.text.data.trim().slice(0, 20);
        if (one.left < -1 || one.right > width + 1) found.push(`"${words}" is cut`);
        for (const two of lines.slice(index + 1)) {
          if (one.text !== two.text && Math.min(one.right, two.right) - Math.max(one.left, two.left) > 1 && Math.min(one.bottom, two.bottom) - Math.max(one.top, two.top) > 1) found.push(`"${words}" meets "${two.text.data.trim().slice(0, 20)}"`);
        }
      });
    }
    return found;
  };
  const SIZES = [[320, 568], [360, 640], [390, 844], [768, 1024], [844, 390], [1024, 768], [1280, 560], [1440, 900], [1920, 1080], [2560, 1440], [5120, 2880]];
  for (const group of [0, 1, 2]) await Promise.all(SIZES.filter((_, index) => index % 3 === group).map(([width, height]) => part({ title: `the texts at ${width}×${height}`, options: { viewport: { width, height } } }, async (context) => {
    await still(context);
    const page = await context.newPage();
    for (const [at, paths] of Object.entries(pagesOf)) for (const path of paths) {
      await page.goto(`${at}${path}`, { waitUntil: 'domcontentloaded' });
      await page.evaluate(() => document.fonts.ready);
      await page.evaluate(() => document.querySelectorAll('details').forEach((one) => { one.open = true; }));
      const found = await page.evaluate(untidy);
      check(`${site(at)}${path} at ${width}×${height} has no text cut or over another (L1, L6)`, found.length === 0, found.slice(0, 4).join(' | '));
    }
  })));
  // The same with letters twice as big, chosen in the browser's settings, and with a wider font, as
  // where the site's own do not arrive.
  const large = await chromium.launch({ args: ['--blink-settings=defaultFontSize=32'] });
  try {
    await Promise.all([[320, 568], [390, 844], [768, 1024], [1024, 768], [1440, 900]].map(async ([width, height]) => {
      const page = await large.newPage({ viewport: { width, height } });
      await still(page);
      for (const [at, path] of [[mainOrigin, '/'], [mainOrigin, '/flowers/shumeigiku'], ...[amigaOrigin, msxOrigin].flatMap((one) => pagesOf[one].map((path) => [one, path]))]) {
        await page.goto(`${at}${path}`);
        await page.evaluate(() => document.fonts.ready);
        const found = await page.evaluate(untidy);
        check(`${site(at)}${path} at ${width}×${height} with 32 px letters has no text cut or over another (L6)`, found.length === 0, found.slice(0, 4).join(' | '));
      }
      await page.close();
    }));
  } finally {
    await large.close();
  }
  await part({ title: 'the texts in a wider font', options: phone }, async (context) => {
    await context.route('**/*.woff2*', (route) => route.abort());
    const page = await context.newPage();
    for (const [width, height] of [[320, 568], [390, 844], [1024, 768]]) {
      await page.setViewportSize({ width, height });
      for (const at of [mainOrigin, amigaOrigin, msxOrigin]) {
      await page.goto(`${at}/`);
      await page.addStyleTag({ content: '* { font-family: Verdana, "DejaVu Sans", sans-serif !important; }' });
      const found = await page.evaluate(untidy);
      check(`${site(at)}/ at ${width}×${height} in Verdana has no text cut or over another (L6)`, found.length === 0, found.slice(0, 4).join(' | '));
      }
    }
  });

  // The pages of the flowers.
  const flowerPages = await (async () => {
    const page = await browser.newPage();
    await page.goto(`${origin}/`);
    const all = await page.locator('.card a').evaluateAll((links) => links.map((link) => link.getAttribute('href')));
    await page.close();
    return all;
  })();
  check('/ links to the 24 flower pages', new Set(flowerPages).size === 24, String(flowerPages.length));
  await Promise.all([[1280, 720], [768, 1024], [390, 844], [320, 568]].map(([width, height]) => part({ title: `the flower pages at ${width}×${height}`, options: { viewport: { width, height } } }, async (context) => {
    const page = await context.newPage();
    const found = [];
    for (const path of flowerPages) {
      await page.goto(`${origin}${path}`, { waitUntil: 'domcontentloaded' });
      await page.evaluate(() => document.fonts.ready);
      found.push(...(await page.evaluate(untidy)).map((one) => `${path}: ${one}`));
      const drawn = await page.locator('.outline').evaluate((svg) => {
        const [out, line] = [svg.getBoundingClientRect(), svg.querySelector('.line').getBoundingClientRect()];
        return line.width > 0 && line.left >= out.left - 1 && line.right <= out.right + 1 && line.top >= out.top - 1 && line.bottom <= out.bottom + 1;
      });
      if (!drawn) found.push(`${path}: the outline is cut`);
    }
    check(`the flower pages at ${width}×${height} have no text cut or over another (L1, L6)`, found.length === 0, `${found.length}: ${found.slice(0, 4).join(' | ')}`);
  })));

  // The anchors of the contents leave the heading in sight, right under the bar.
  for (const [name, options] of [['1280 px', { viewport: { width: 1280, height: 900 } }], ['390 px', phone]]) {
    await part({ title: `the anchors at ${name}`, options }, async (context) => {
      const { page } = await open(context, '/');
      await page.addStyleTag({ content: 'html { scroll-behavior: auto !important; }' });
      const anchors = await page.locator('#site-menu a[href^="/#"]').evaluateAll((links) => links.map((link) => link.getAttribute('href').slice(2)));
      check('/ has every place of its contents', anchors.length === 13, anchors.join(' '));
      for (const anchor of [...anchors, 'flowers', 'statistics']) {
        const [menu, section, first] = await page.evaluate((anchor) => {
          location.hash = anchor;
          const target = document.getElementById(anchor);
          const top = (element) => element.getBoundingClientRect();
          return [top(document.querySelector('header.top')).bottom, top(target).top, top(target.querySelector('h2, .today, dt')).top];
        }, anchor);
        check(`/#${anchor} opens right under the bar at ${name} (L7)`, Math.abs(section - menu) < 2 && first >= menu, `${menu} ${section} ${first}`);
      }
      // The bar is solid, and nothing of the page comes over it wherever the page is.
      const covered = await page.evaluate(async () => {
        const bar = document.querySelector('header.top');
        const found = /\/|rgba|transparent/.test(getComputedStyle(bar).backgroundColor) ? ['the bar is not solid'] : [];
        for (let at = 0; at < document.body.scrollHeight; at += 400) {
          scrollTo(0, at);
          const { bottom, width } = bar.getBoundingClientRect();
          for (let x = 4; x < width; x += width / 12) if (!bar.contains(document.elementFromPoint(x, bottom - 6))) found.push(`${at} at ${x}`);
        }
        return found;
      });
      check(`/ keeps the bar over the page at ${name} (L7)`, covered.length === 0, covered.slice(0, 4).join(' | '));
    });
  }

  // Plate I: the cherry comes apart with the keyboard; without a script the slider is not there.
  await part({ title: 'the cherry', options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    const { page } = await open(context, '/');
    const top = () => page.locator('.cherry .petal').first().evaluate((petal) => petal.getBoundingClientRect().top - petal.closest('svg').getBoundingClientRect().top);
    const before = await top();
    await page.locator('#open').focus();
    await page.keyboard.press('End');
    check('/ takes the cherry apart with the keyboard (K4)', (await top()) < before - 20, `${before} ${await top()}`);
    check('/ says how far it is (A5)', (await page.locator('#open').getAttribute('aria-valuetext')) === '100 per cent apart');
  });

  // Plate II: today on the calendar, also over the new year.
  await part({ title: 'today', options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    const page = await context.newPage();
    for (const [day, open, closed] of [['2026-04-10', 'sakura', 'kiku'], ['2026-07-20', 'himawari', 'sakura'], ['2026-12-31', 'suisen', 'ume'], ['2027-01-01', 'suisen', 'kiku']]) {
      await page.clock.setFixedTime(new Date(`${day}T12:00:00`));
      await page.goto(`${origin}/`);
      const said = await page.textContent('.today');
      check(`/ says what is in season on ${day} (M3)`, said.includes(open) && !said.includes(closed), said);
      const [share, line] = await page.locator('.bar').first().evaluate((bar) => [getComputedStyle(bar.closest('.cal')).getPropertyValue('--day') / 12, parseFloat(getComputedStyle(bar, '::after').left) / bar.clientWidth]);
      const real = (new Date(`${day}T12:00:00Z`) - new Date(`${day.slice(0, 4)}-01-01T00:00:00Z`)) / 365 / 864e5;
      check(`/ draws the line of ${day} in its place (M3)`, Math.abs(share - line) < 0.01 && Math.abs(real - line) < 0.012, `${share} ${line} ${real}`);
    }
  });

  // The cover is the garden of the season, as in the game, and only that picture is asked for (P6b).
  await part({ title: 'the cover', options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    const page = await context.newPage();
    const asked = [];
    page.on('request', (request) => { if (/garden-/.test(request.url())) asked.push(request.url().match(/garden-(\w+)/)[1]); });
    for (const [day, season] of [['2026-03-01', 'spring'], ['2026-08-31', 'summer'], ['2026-09-01', 'autumn'], ['2026-12-01', 'winter'], ['2027-02-28', 'winter']]) {
      asked.length = 0;
      await page.clock.setFixedTime(new Date(`${day}T12:00:00`));
      await page.goto(`${origin}/`, { waitUntil: 'networkidle' });
      check(`/ on ${day} opens on the garden in ${season}, and asks for no other`, asked.join(' ') === season && (await page.locator('.cover img').first().getAttribute('alt')).includes(season), asked.join(' '));
    }
  });
  // The bars tell months: they have their length wherever the page is, never less.
  await part({ title: 'the bars', options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    const { page } = await open(context, '/');
    const short = await page.evaluate(async () => {
      const found = new Set();
      const calendar = document.querySelector('.cal');
      for (let at = calendar.offsetTop - innerHeight; at < calendar.offsetTop + calendar.offsetHeight; at += 150) {
        scrollTo({ top: at, behavior: 'instant' });
        await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
        for (const bar of document.querySelectorAll('.bar i')) {
          const months = bar.style.getPropertyValue('--b') - bar.style.getPropertyValue('--a');
          if (Math.abs(bar.getBoundingClientRect().width / bar.parentElement.clientWidth - months / 12) > 0.005) found.add(bar.closest('li').querySelector('b').textContent);
        }
      }
      return [...found];
    });
    check('/ draws every bar whole at every point of the scroll (M3)', short.length === 0, short.join(' '));
  });
  // Every card fits a phone with its button to close it, or keeps the button in sight.
  await part({ title: 'the cards on a phone', options: phone }, async (context) => {
    const { page } = await open(context, '/');
    const hidden = await page.evaluate(async () => {
      const found = [];
      for (const card of document.querySelectorAll('.card')) {
        card.showPopover();
        await new Promise((done) => setTimeout(done, 20));
        const [button, box] = [card.querySelector('.close').getBoundingClientRect(), card.getBoundingClientRect()];
        if (button.bottom > Math.min(box.bottom, innerHeight) + 1 || card.scrollHeight > card.clientHeight + 1) found.push(`${card.id} ${card.scrollHeight - card.clientHeight}`);
        card.hidePopover();
      }
      return found;
    });
    check('/ shows every card whole on a phone, with its button (K4)', hidden.length === 0, hidden.join(', '));
  });

  // What the scroll brings in is all there once it is in the middle of the window (M3).
  await part({ title: 'the plates as they arrive', options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    const { page, errors } = await open(context, '/');
    await page.addStyleTag({ content: 'html { scroll-behavior: auto !important; }' });
    const faded = await page.evaluate(async () => {
      const found = [];
      for (const one of document.querySelectorAll('.coats li, .plate > .text')) {
        one.scrollIntoView({ block: one.offsetHeight > innerHeight ? 'start' : 'center' });
        await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
        const { opacity, scale } = getComputedStyle(one);
        if (Number(opacity) < 0.99 || !(scale === 'none' || parseFloat(scale) > 0.99)) found.push(`${one.className || one.tagName} ${one.textContent.trim().slice(0, 20)} ${opacity} ${scale}`);
      }
      return found;
    });
    check('/ shows every plate whole in the middle of the window (M3)', faded.length === 0, faded.slice(0, 4).join(' | '));
    check('/ has no errors after the scroll (C3)', errors.length === 0, errors.join(' | '));
  });
  await part({ title: 'the atlas without JavaScript', options: { viewport: { width: 1280, height: 900 }, javaScriptEnabled: false } }, async (context) => {
    const { page } = await open(context, '/');
    check('/ without JavaScript has no slider that does nothing', !(await page.isVisible('#open')));
    check('/ without JavaScript says nothing of today', !(await page.isVisible('.today')));
    await page.locator('.cal button.row').nth(5).click();
    check('/ without JavaScript opens a card (K4)', await page.isVisible('#blossom-fuji'));
  });
  // L5: on paper.
  await part({ title: 'the printed atlas', options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
    const { page } = await open(context, '/');
    const pages = (await page.pdf({ preferCSSPageSize: true })).toString('latin1').match(/\/Type \/Page\b/g).length;
    check('/ prints whole, on a reasonable number of pages (L5)', pages >= 6 && pages <= 24, `${pages} pages`);
  });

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
  for (const colorScheme of ['light', 'dark']) await part({ title: `contrast and the flowers, ${colorScheme}`, options: { ...phone, colorScheme } }, async (context) => {
    await still(context);
    for (const [at, path] of [...['/', '/app', '/statistics', '/status', '/flowers/sakura', '/flowers/hasu', '/flowers/kiku', '/flowers/ryu-no-tama'].map((one) => [mainOrigin, one]), ...[amigaOrigin, msxOrigin].flatMap((one) => pagesOf[one].map((path) => [one, path]))]) {
      origin = at;
      const name = `${site(at)}${path}`;
      const { page, errors, response } = await open(context, path);
      check(`${name} answers`, response.status() === (path === '/nowhere' ? 404 : 200), String(response.status()));
      const found = await page.evaluate(faint);
      check(`${name} has AA contrast, ${colorScheme} (A2)`, found.length === 0, found.slice(0, 5).join(' | '));
      check(`${name} does not scroll sideways at 390 px (L1)`, !(await overflows(page)));
      // What is written in the machine's letters is not in the site's.
      await page.evaluate(() => document.querySelectorAll('.lead :is(code, kbd)').forEach((one) => one.remove()));
      // The font has every character of the headings: scripts/site-fonts.sh cuts it to them. A whole text in
      // Japanese is in the system's fonts (ADR 0056), but for the name of the game.
      const session = await context.newCDPSession(page);
      await session.send('DOM.enable');
      await session.send('CSS.enable');
      const { root } = await session.send('DOM.getDocument');
      const { nodeIds } = await session.send('DOM.querySelectorAll', { nodeId: root.nodeId, selector: path.startsWith('/ja/') ? '.brand, .ja' : 'h1, h2, h3, h4, [lang="ja"]:not(main p:not(.ja)), .row b, .lat i, .lead' });
      const strangers = new Set();
      for (const nodeId of nodeIds) {
        const { fonts } = await session.send('CSS.getPlatformFontsForNode', { nodeId });
        for (const font of fonts) if (!font.isCustomFont) strangers.add(font.familyName);
      }
      check(`${name} writes its headings and names in the site's fonts (P7)`, strangers.size === 0, [...strangers].join(', '));
      const shape = await structure(page);
      check(`${name} has one <h1>, no skipped heading level and the landmarks (A3, A4)`, shape.h1 === 1 && !shape.skipped && shape.landmarks, JSON.stringify(shape));
      check(`${name} has no console or script errors (C3)`, errors.length === 0, errors.join(' | '));
      await page.close();
    }
    origin = mainOrigin;
  });

  // The guide to the app: the steps for the visitor's device first, and the browser's own question.
  const agents = {
    apple: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1',
    android: 'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36',
    mac: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15',
    computer: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36',
  };
  await Promise.all(Object.entries(agents).map(([device, userAgent]) => part({ title: `/app on ${device}`, options: { userAgent } }, async (context) => {
    const { page } = await open(context, '/app');
    const order = await page.locator('[data-device]').evaluateAll((all) => all.map((one) => one.dataset.device));
    check(`/app begins with the steps for ${device}`, order[0] === device && order.length === 4, order.join(' '));
  })));
  // Where the browser cannot ask, as on every iPhone, and without a script, there is no button.
  for (const [name, options] of [['a browser that cannot ask', phone], ['no script', { ...phone, javaScriptEnabled: false }]]) {
    await part({ title: `/app with ${name}`, options }, async (context) => {
      await context.addInitScript(() => { delete window.onbeforeinstallprompt; });
      const page = await context.newPage();
      await page.goto(`${origin}/app`);
      check(`/app has no install button with ${name}`, !(await page.locator('#install').isVisible()) && (await page.locator('#install').count()) === 1);
    });
  }
  await part({ title: 'the install button', options: phone }, async (context) => {
    await context.addInitScript(() => Object.defineProperty(Navigator.prototype, 'gpu', { value: {}, configurable: true }));
    const { page } = await open(context, '/app');
    const seen = () => page.locator('#install').isVisible();
    const below = () => page.locator('#install-steps').evaluate((section) => section.getBoundingClientRect().top);
    const offer = () => page.evaluate(() => {
      const event = new Event('beforeinstallprompt', { cancelable: true });
      event.prompt = () => { window.asked = (window.asked ?? 0) + 1; };
      window.dispatchEvent(event);
      return event.defaultPrevented;
    });
    const at = await below();
    check('/app has no install button before the browser allows it', !(await seen()));
    check('/app asks in the browser\'s place', await offer());
    check('/app shows the button without moving anything (P3)', (await seen()) && (await below()) === at);
    await page.locator('#install').click();
    check('/app opens the browser\'s question, once', (await page.evaluate(() => window.asked)) === 1 && !(await seen()));
    await offer();
    await page.evaluate(() => window.dispatchEvent(new Event('appinstalled')));
    check('/app has no button once the app is installed', !(await seen()));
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

  // An iPhone is told to update only if its system has no WebGPU at all.
  for (const [title, gpu, words] of [['no WebGPU', false, 'Software Update'], ['WebGPU and no adapter', true, 'no graphics card']]) {
    const iphone = { ...phone, userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Mobile/15E148 Safari/604.1' };
    await part({ title: `/play on an iPhone with ${title}`, options: iphone }, async (context) => {
      await context.addInitScript((has) => {
        const gpu = has ? { requestAdapter: async () => null } : undefined;
        Object.defineProperty(Navigator.prototype, 'gpu', { get: () => gpu, configurable: true });
      }, gpu);
      const { page } = await open(context, '/play');
      await page.waitForSelector('#unsupported:not([hidden])', { timeout: 5000 }).catch(() => {});
      const text = await page.textContent('#unsupported-text');
      check(`/play on an iPhone with ${title} says what helps (C4)`, text.includes(words), text);
    });
  }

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
        const hero = document.querySelector('.cover img');
        return {
          hero: hero?.getAttribute('fetchpriority') === 'high' && !hero.hasAttribute('loading'),
          lazy: all.filter((image) => image !== hero).every((image) => image.loading === 'lazy'),
          sized: all.every((image) => image.getAttribute('width') && image.getAttribute('height')),
          // The layers over the first are described with it.
          alt: all.every((image) => image.getAttribute('alt') || (image.hasAttribute('alt') && image.matches('.whole img + img'))),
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

    await part({ title: `${name}: the cover`, options: { viewport: { width: 1280, height: 900 } } }, async (context) => {
      const page = await context.newPage();
      for (const [day, season] of [['2026-03-01', 'spring'], ['2026-08-31', 'summer'], ['2026-09-01', 'autumn'], ['2027-02-28', 'winter']]) {
        await page.clock.setFixedTime(new Date(`${day}T12:00:00`));
        await page.goto(`${at}/`);
        check(`${name} / on ${day} opens on the machine in ${season}`, (await page.locator('.cover img').getAttribute('alt')).includes(` in ${season},`) && (await page.locator('.cover img').count()) === 1);
      }
      for (const other of ['https://hirahira.keepcalm.fun/', name === 'Amiga' ? 'https://msx.hirahira.keepcalm.fun/' : 'https://amiga.hirahira.keepcalm.fun/']) {
        check(`${name} / leads to ${other} from the bar`, await page.locator(`header.top .sites a[href="${other}"]`).isVisible());
      }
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
      // The installed app is the player alone, as large as the window. Chromium cannot be told that it is
      // one: the rules for it are made to hold here.
      const alone = await page.evaluate(() => {
        let rules = 0;
        for (const style of document.querySelectorAll('style')) style.textContent = style.textContent.replace(/\(display-mode: standalone\)/g, () => { rules += 1; return 'all'; });
        const box = document.querySelector('iframe').getBoundingClientRect();
        const gone = ['header.top', 'footer', 'main h1', 'main .lead'].every((one) => getComputedStyle(document.querySelector(one)).display === 'none');
        return [rules, gone, box.left, box.top, box.width, box.height];
      });
      check(`${name} /play as an app is the player alone`, JSON.stringify(alone) === '[1,true,0,0,390,844]', JSON.stringify(alone));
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
