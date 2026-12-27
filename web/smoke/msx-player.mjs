// Checks the MSX site's player (scripts/build-msx-player.sh) in Chromium, in the site as it is to be
// published: the core's reference game ends as on the Mac, and the game's own ROM reaches its menu
// and answers to the touch buttons.
//
// Usage: node web/smoke/msx-player.mjs <site folder> <hirahira-core.rom> [folder for the pictures]
import { readFile } from 'node:fs/promises';
import { chromium } from 'playwright';
import { serve } from './serve.mjs';

const [folder, core, pictures] = process.argv.slice(2);
// What the ROM of `make -C msx core` writes on the screen at the end (FINGERPRINT in msx/Makefile).
const REFERENCE = 'Core check: 8007F19C';
const server = await serve(folder);
const url = `http://127.0.0.1:${server.address().port}/player/`;
const browser = await chromium.launch();
const started = performance.now();
let failures = 0;
function check(name, passed, detail = '') {
  console.log(`${passed ? 'ok  ' : 'FAIL'} ${name}${detail ? `: ${detail}` : ''}`);
  if (!passed) failures += 1;
}
const seconds = (from) => `${((performance.now() - from) / 1000).toFixed(0)} s`;
const wait = (time) => new Promise((resolve) => setTimeout(resolve, time));

async function open(options, rom) {
  const page = await browser.newPage(options);
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  if (rom) await page.route('**/rom/hirahira.rom', (route) => route.fulfill({ body: rom, contentType: 'application/octet-stream' }));
  await page.goto(url);
  await page.click('#go');
  await page.waitForSelector('#start', { state: 'hidden', timeout: 30000 });
  return { page, errors };
}

// The emulated MSX's memory is in the emulator's: the text on its screen is there as it is.
function onScreen(page, text) {
  return page.evaluate((text) => {
    const bytes = new TextEncoder().encode(text);
    for (let at = HEAPU8.indexOf(bytes[0]); at >= 0; at = HEAPU8.indexOf(bytes[0], at + 1)) {
      if (bytes.every((byte, index) => HEAPU8[at + index] === byte)) return true;
    }
    return false;
  }, text);
}

async function referenceGame() {
  const { page, errors } = await open({}, await readFile(core));
  const from = performance.now();
  let ended = false;
  while (!ended && performance.now() - from < 240000) {
    await wait(3000);
    ended = await onScreen(page, REFERENCE);
  }
  if (pictures) await page.screenshot({ path: `${pictures}/player-core.png` });
  check('the reference game ends as on the Mac', ended && !errors.length, `${seconds(from)} ${errors.join(' | ')}`);
  await page.close();
}

// The picture as the visitor sees it, small: its number of colours, and its pixels.
async function look(page, name) {
  const png = await page.locator('#canvas').screenshot(pictures ? { path: `${pictures}/player-${name}.png` } : {});
  return page.evaluate(async (png) => {
    const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
    const context = new OffscreenCanvas(136, 120).getContext('2d');
    context.imageSmoothingEnabled = false;
    context.drawImage(image, 0, 0, 136, 120);
    const pixels = [...new Uint32Array(context.getImageData(0, 0, 136, 120).data.buffer)];
    return { colours: new Set(pixels).size, pixels };
  }, png.toString('base64'));
}
const changed = (one, two) => one.pixels.filter((pixel, at) => pixel !== two.pixels[at]).length / one.pixels.length;

async function theGame() {
  const { page, errors } = await open({ viewport: { width: 390, height: 560 }, hasTouch: true, isMobile: true });
  const hold = async (code) => {
    const at = page.locator(`#pad [data-code="${code}"]`);
    await at.dispatchEvent('pointerdown', { pointerId: 1 });
    await wait(150);
    await at.dispatchEvent('pointerup', { pointerId: 1 });
  };
  // The title gives way to the menu on its own: the painting has many more colours.
  let menu = await look(page, 'menu');
  for (const from = performance.now(); menu.colours <= 100 && performance.now() - from < 40000;) {
    await wait(1000);
    menu = await look(page, 'menu');
  }
  // The rest of the menu is drawn.
  await wait(3000);
  menu = await look(page, 'menu');
  await wait(1000);
  const later = await look(page, 'menu');
  await hold('Space');
  await wait(5000);
  const game = await look(page, 'game');
  check('the game shows its painting', menu.colours > 100, `${menu.colours} colours`);
  check('a touch button starts a game', changed(menu, game) > 0.05 && changed(menu, game) > 2 * changed(menu, later),
    `${(100 * changed(menu, game)).toFixed(1)}% of the picture changed, ${(100 * changed(menu, later)).toFixed(1)}% on its own`);
  // The falling pair moves the picture; the pause, once drawn, is still but for the painting's own movements.
  await hold('KeyP');
  await wait(1500);
  const paused = await look(page, 'paused');
  await wait(3000);
  const still = await look(page, 'paused');
  await hold('KeyP');
  await wait(1500);
  const resumed = await look(page, 'resumed');
  const field = (one, two) => `${(100 * changed(one, two)).toFixed(1)}%`;
  check('the touch button P pauses and resumes',
    changed(paused, resumed) > 0.02 && changed(paused, still) < changed(paused, resumed),
    `${field(paused, still)} changed in the pause, ${field(still, resumed)} at its end`);
  check('the player has no script errors', errors.length === 0, errors.join(' | '));
  await page.close();
}

try {
  await Promise.all([referenceGame(), theGame()]);
} finally {
  await browser.close();
  server.close();
}
console.log(`${failures} failed in ${seconds(started)}`);
process.exitCode = failures ? 1 : 0;
