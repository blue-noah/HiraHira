// What can go wrong around the browser game: the GPU goes away while it plays, the program stops, and
// the player wants the browser's own keys. Reads the telemetry of `/play?telemetry`.
//
// Usage: node web/smoke/trouble.mjs [dist folder]      (scripts/build-web.sh makes web/dist)
import { chromium } from 'playwright';
import { WITH_GPU } from './gpu.mjs';
import { serve } from './serve.mjs';

const folder = process.argv[2] ?? new URL('../dist', import.meta.url).pathname;
const server = await serve(folder);
const browser = await chromium.launch({
  channel: 'chromium',
  args: WITH_GPU,
});
const failures = [];
const expect = (right, what) => { console.log(`${right ? 'ok  ' : 'FAIL'} ${what}`); if (!right) failures.push(what); };

try {
  const page = await (await browser.newContext({ viewport: { width: 640, height: 480 } })).newPage();
  const lines = [];
  page.on('console', message => message.text().startsWith('HH ') && lines.push(message.text()));
  const said = async (words, from) => {
    for (let wait = 0; wait < 400; wait += 1) {
      if (lines.slice(from).some(line => line.includes(words))) return true;
      await page.waitForTimeout(50);
    }
    return false;
  };
  // The devices the game gets, and the frames it sends to the last one.
  await page.addInitScript(() => {
    globalThis.devices = [];
    globalThis.frames = 0;
    const request = GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice = async function (...given) {
      const device = await request.apply(this, given);
      devices.push(device);
      return device;
    };
    const submit = GPUQueue.prototype.submit;
    GPUQueue.prototype.submit = function (...given) {
      if (this === devices.at(-1)?.queue) frames += 1;
      return submit.apply(this, given);
    };
  });
  // The network goes away while the paintings are downloaded, and comes back.
  let refused = 0;
  await page.route('**/backgrounds/**', route => {
    if (refused >= 4) return route.continue();
    refused += 1;
    return route.abort();
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/play?telemetry`);
  expect(await said('picture', 0), 'the game draws');
  const hung = () => new Set(lines.filter(line => / painting /.test(line)).map(line => line.match(/name=(\S+)/)?.[1])).size;
  for (let wait = 0; wait < 400 && hung() < 4; wait += 1) await page.waitForTimeout(50);
  expect(refused === 4 && hung() === 4, 'the paintings that did not arrive are asked for again');

  // The shortcuts of the browser stay its own; the keys of the game do not scroll the page.
  const taken = (key, init = {}) => page.evaluate(([code, init]) => {
    const event = new KeyboardEvent('keydown', { code, key: code, bubbles: true, cancelable: true, ...init });
    document.querySelector('canvas').dispatchEvent(event);
    return event.defaultPrevented;
  }, [key, init]);
  for (const init of [{ ctrlKey: true }, { metaKey: true }]) {
    expect(!await taken('KeyR', init), `${Object.keys(init)[0]} with R is the browser's`);
  }
  expect(!await taken('Tab'), 'Tab is the browser\'s');
  expect(await taken('ArrowDown'), 'the arrows are the game\'s');

  let from = lines.length;
  await page.keyboard.press('Enter');
  expect(await said('play', from) && await said('pause on=false', from), 'the game begins');
  from = lines.length;
  await page.evaluate(() => devices.at(-1).destroy());
  await page.waitForFunction(() => devices.length === 2, null, { timeout: 20_000 }).catch(() => {});
  expect(await page.evaluate(() => devices.length) === 2, 'without its GPU the game asks for another');
  expect(await said('pause on=true', from), 'and waits paused');
  const before = await page.evaluate(() => frames);
  await page.waitForTimeout(1000);
  expect(await page.evaluate(() => frames) > before, 'and draws again');
  expect(await page.locator('#unsupported').isHidden(), 'and the page has nothing to explain');

  await page.evaluate(() => dispatchEvent(new CustomEvent('hirahira-panic', { detail: 'the test' })));
  expect(await page.locator('#unsupported-title').textContent() === 'The garden has stopped'
    && await page.locator('#unsupported').isVisible(), 'a program that stops is told');
} catch (error) {
  failures.push(error.message);
  console.error(error.message);
} finally {
  await browser.close();
  server.close();
}
process.exitCode = failures.length ? 1 : 0;
