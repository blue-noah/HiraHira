// Plays the browser game with fingers, on a screen like an iPhone's, three pixels a point, and reads
// what each gesture did from the telemetry (`/play?telemetry`), as keys.mjs does with the keys. The
// fingers tremble by a few points, as real ones do: measured in pixels they would be drags.
//
// Usage: node web/smoke/gestures.mjs [dist folder]      (scripts/build-web.sh makes web/dist)
import { chromium } from 'playwright';
import { WITH_GPU } from './gpu.mjs';
import { serve } from './serve.mjs';

const folder = process.argv[2] ?? new URL('../dist', import.meta.url).pathname;
// Small, because CI draws without a graphics card, and nine times the points are many pixels.
const [WIDTH, HEIGHT] = [200, 320];
// A frame that lasts too long makes a moving finger look still: then the gesture is made again.
const TRIES = 6;
const server = await serve(folder);
const browser = await chromium.launch({
  channel: 'chromium',
  args: WITH_GPU,
});
const failures = [];
let made = 0;

try {
  const context = await browser.newContext({ viewport: { width: WIDTH, height: HEIGHT }, deviceScaleFactor: 3, hasTouch: true, isMobile: true });
  const page = await context.newPage();
  const lines = [];
  page.on('console', message => message.text().startsWith('HH ') && lines.push(message.text().split(' ').slice(2).join(' ')));
  page.on('pageerror', error => failures.push(`the game stopped: ${error.message}`));
  const said = async (words, from, tries = 60) => {
    for (let wait = 0; wait < tries; wait += 1) {
      if (lines.slice(from).some(line => line.startsWith(words))) return true;
      await page.waitForTimeout(50);
    }
    return false;
  };
  const session = await context.newCDPSession(page);
  const touch = (type, points) => session.send('Input.dispatchTouchEvent', { type, touchPoints: points.map(([x, y], id) => ({ x, y, id })) });
  // Each gesture is the places its fingers go through, and how long they wait at each.
  const gesture = async (name, steps, pause, ...expected) => {
    made += 1;
    for (let attempt = 1; ; attempt += 1) {
      const from = lines.length;
      if (pause) {
        await touch('touchStart', steps[0]);
        for (const step of steps.slice(1)) {
          await page.waitForTimeout(pause);
          await touch('touchMove', step);
        }
        await page.waitForTimeout(pause);
        await touch('touchEnd', []);
      } else {
        // All at once: a tap lasts 200 ms at most, and here each answer can wait for a slow frame.
        await Promise.all([touch('touchStart', steps[0]), ...steps.slice(1).map(step => touch('touchMove', step)), touch('touchEnd', [])]);
      }
      const missing = [];
      for (const words of expected) if (!await said(words, from)) missing.push(words);
      if (!missing.length) return;
      const found = JSON.stringify(lines.slice(from));
      if (attempt === TRIES) {
        failures.push(`${name}: "${missing.join('", "')}" was not said, but ${found}`);
        return;
      }
      console.log(`${name}, again: ${found}`);
      if (found.includes('menu open=true') && !found.includes('menu open=false')) {
        const before = lines.length;
        await page.keyboard.press('Escape');
        await said('menu open=false', before);
      }
    }
  };
  await page.goto(`http://127.0.0.1:${server.address().port}/play?telemetry`);
  if (!await said('picture', 0, 400)) throw new Error(`the game drew nothing: ${JSON.stringify(lines)}`);
  await page.keyboard.press('Enter');
  if (!await said('play', 0)) throw new Error('the game did not begin');

  const [x, y] = [90, 130];
  await gesture('a tap', [[[x, y]], [[x + 6, y + 5]]], 0, 'gesture is=Tap');
  await gesture('a tap with two fingers', [[[x, y], [x + 60, y]], [[x + 5, y + 5], [x + 64, y - 5]]], 0, 'gesture is=TwoFingerTap');
  for (const [name, dx, dy, direction] of [['left', -60, 0, 'Left'], ['right', 60, 0, 'Right'], ['bottom', 0, 120, 'Down']]) {
    const path = [0, 0.25, 0.5, 0.75, 1].map(part => [[x + dx * part, y + dy * part]]);
    await gesture(`a drag to the ${name}`, path, 40, `gesture is=Drag(${direction})`, 'gesture is=Lift');
  }
  await gesture('a finger held still', [[[x, y]], [[x + 4, y - 4]]], 450, 'menu open=true');
} catch (error) {
  failures.push(error.message);
} finally {
  await browser.close();
  server.close();
}
for (const failure of failures) console.error(`FAIL ${failure}`);
console.log(`${made} gestures made, ${failures.length} failures`);
process.exitCode = failures.length ? 1 : 0;
