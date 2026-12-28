// An emulator's site without a network (ADR 0052), as scripts/build-amiga-site.sh and
// scripts/build-msx-site.sh make it: the player is kept after the first start, opens and runs with no
// network, and a page that was open goes on with its own player when a new version is published. The
// worker itself, its updates and its removal, is tested in offline.mjs.
//
// Usage: node web/smoke/offline-player.mjs <web/amiga-dist | web/msx-dist> [chromium | webkit]
import { readFile } from 'node:fs/promises';
import * as playwright from 'playwright';
import { serve } from './serve.mjs';

const [folder, engine = 'chromium'] = process.argv.slice(2);
let failures = 0;
function check(name, passed, detail = '') {
  console.log(`${passed ? 'ok  ' : 'FAIL'} ${name}${detail ? `: ${detail}` : ''}`);
  if (!passed) failures += 1;
}
let network = 'up';
const reached = [];
const server = await serve(folder, 0, (request) => {
  if (network === 'down') return Boolean(request.socket.destroy());
  // The next version is published: the player's folder of this one is no longer there.
  if (network === 'next' && request.url.startsWith('/player-build/')) return Boolean(request.socket.destroy());
  reached.push(request.url);
  return false;
});
const url = `http://127.0.0.1:${server.address().port}/play`;
const browser = await playwright[engine].launch();
const context = await browser.newContext({ viewport: { width: 1000, height: 900 } });

// Opens the page, presses Start in the emulator's frame and waits for its picture to have colours.
async function start(name) {
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto(url);
  const frame = page.frameLocator('.screen iframe');
  await frame.getByRole('button', { name: /start/i }).first().click();
  const canvas = frame.locator('canvas').first();
  let colours = 0;
  for (let wait = 0; wait < 60 && colours < 32; wait += 1) {
    await page.waitForTimeout(1000);
    const png = (await canvas.screenshot()).toString('base64');
    colours = await page.evaluate(async (png) => {
      const bytes = Uint8Array.from(atob(png), (character) => character.charCodeAt(0));
      const image = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
      const context = Object.assign(document.createElement('canvas'), { width: 160, height: 120 }).getContext('2d');
      context.imageSmoothingEnabled = false;
      context.drawImage(image, 0, 0, 160, 120);
      return new Set(new Uint32Array(context.getImageData(0, 0, 160, 120).data.buffer)).size;
    }, png);
  }
  check(`${name}, the emulator runs`, colours >= 32 && errors.length === 0, `${colours} colours ${errors.join(' | ')}`);
  return page;
}

try {
  const first = await start('at the first visit');
  let kept = [];
  for (let wait = 0; wait < 60 && !kept[0]; wait += 1) {
    await first.waitForTimeout(500);
    kept = await first.evaluate(async () => {
      const registration = await navigator.serviceWorker.getRegistration('/play');
      return registration?.active ? [registration.active.state, ...await caches.keys()] : [];
    });
  }
  const build = (await readFile(`${folder}/play.html`, 'utf8')).match(/hirahira-build" content="(\w+)"/)[1];
  check('the player is kept', kept[1] === `hirahira-${build}` && kept.length === 2, kept.join(' '));
  await first.close();
  reached.length = 0;
  await (await start('at the second visit')).close();
  check('which downloads no player', !reached.some((address) => address.startsWith('/player-build/')), reached.join(' '));
  network = 'next';
  await (await start('from a page of the version before')).close();
  network = 'down';
  await (await start('without a network')).close();
} catch (error) {
  check('the test ends', false, error.stack);
} finally {
  await browser.close();
  server.close();
  server.closeAllConnections();
}
console.log(`${failures} failed in ${performance.now() / 1000 | 0} s`);
process.exitCode = failures ? 1 : 0;
