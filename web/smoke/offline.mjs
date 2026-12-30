// The game without a network, and its updates (ADR 0052), in Chromium and in WebKit: the first visit, a
// start with the network gone, silent or in error, a new version while a page is open, a version
// published by halves, no room, no service workers, and the removal.
//
// The builds are those of scripts/build-web.sh with a stand-in for the game, which needs no GPU; then, in
// Chromium, the game itself is played with no network and opened on today's garden.
//
// Usage: node web/smoke/offline.mjs [dist folder] [chromium | webkit]      (scripts/build-web.sh makes web/dist)
import { execFileSync } from 'node:child_process';
import { cp, mkdtemp, readFile, readdir, rename, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as playwright from 'playwright';
import { WITH_GPU } from './gpu.mjs';
import { serve } from './serve.mjs';

const dist = process.argv[2] ?? fileURLToPath(new URL('../dist', import.meta.url));
const engines = process.argv[3] ? [process.argv[3]] : ['chromium', 'webkit'];
const script = fileURLToPath(new URL('../../scripts/offline.py', import.meta.url));
const policy = fileURLToPath(new URL('../cloudflare/policy.mjs', import.meta.url));
const work = await mkdtemp(join(tmpdir(), 'hirahira-offline-'));
const failures = [];
let passed = 0;
let where = '';
function check(name, condition, detail = '') {
  if (condition) passed += 1;
  else failures.push(`${where}: ${name}${detail === '' ? '' : `: ${JSON.stringify(detail)}`}`);
}

// A build to publish, with the game's stand-in: it says its name in the title and draws nothing.
const paintings = (await readFile(join(dist, 'play-worker.js'), 'utf8')).match(/\/backgrounds\/[\w.-]+\?v=[0-9a-f]{12}/g);
async function build(letter, change = (page) => page) {
  const folder = join(work, letter);
  await cp(dist, folder, { recursive: true });
  const [version] = await readdir(join(folder, 'v'));
  const mine = letter.repeat(12);
  await rename(join(folder, 'v', version), join(folder, 'v', mine));
  await writeFile(join(folder, 'v', mine, 'hirahira.js'), `export default async function () {
    document.body.append(document.createElement('canvas'));
    const wasm = await fetch(new URL('hirahira_bg.wasm', import.meta.url));
    const painting = await fetch('${paintings[0]}');
    if (!wasm.ok || !painting.ok) throw new Error('a file is missing');
    document.title = 'started ${letter}';
  }`);
  const page = join(folder, 'play.html');
  await writeFile(page, change((await readFile(page, 'utf8')).replaceAll(version, mine)));
  execFileSync('python3', [script, folder, `/v/${mine}/hirahira.js`, `/v/${mine}/hirahira_bg.wasm`, ...paintings]);
  // The page's scripts have changed, and the policy knows them by their content (ADR 0055).
  execFileSync('node', [policy, folder], { stdio: 'pipe' });
  return folder;
}
const [a, b, c, d] = await Promise.all(['a', 'b', 'c', 'd'].map((letter) => build(letter)));
// The switch of site/data/offline.toml: the page no longer asks for the worker.
const [, asks, removes] = (await readFile(new URL('../../site/templates/offline.js.txt', import.meta.url), 'utf8')).match(/\{% if offline\.keep %\}([\s\S]*?)\{% else %\}([\s\S]*?)\{% endif %\}/);
const removal = await build('e', (page) => page.replace(asks, removes));
const named = async (folder) => `hirahira-${(await readFile(join(folder, 'play.html'), 'utf8')).match(/hirahira-build" content="(\w+)"/)[1]}`;

// What is published, how the network is, and what reached the statistics.
let live = a;
let network = 'up';
let workerFrom = null;
let stats = 0;
const server = await serve(() => live, 0, (request, response) => {
  if (network === 'down') return Boolean(request.socket.destroy());
  if (request.url === '/api/stats') {
    stats += 1;
    return Boolean(response.writeHead(204).end());
  }
  if (network === 'silent' && request.url.startsWith('/play?')) return true;
  if (network === 'error') return Boolean(response.writeHead(503, { 'content-type': 'text/html' }).end('<title>503</title>'));
  if (workerFrom && request.url === '/play-worker.js') {
    readFile(join(workerFrom, 'play-worker.js')).then((body) => response.writeHead(200, { 'content-type': 'text/javascript' }).end(body));
    return true;
  }
  return false;
});
const origin = `http://127.0.0.1:${server.address().port}`;

// Waits until `ask` gives what is expected, or for ten seconds.
async function until(ask, expected) {
  let answer;
  for (let wait = 0; wait < 100; wait += 1) {
    answer = await ask().catch((error) => error.message);
    if (JSON.stringify(answer) === JSON.stringify(expected)) return { ok: true, answer };
    await new Promise((done) => setTimeout(done, 100));
  }
  return { ok: false, answer };
}
async function waits(name, ask, expected) {
  const { ok, answer } = await until(ask, expected);
  check(name, ok, answer);
}

async function visitor(browser, options = {}, prepare = () => {}) {
  const context = await browser.newContext(options);
  // The page looks for a GPU before it loads the game: the stand-in needs none.
  await context.addInitScript(() => Object.defineProperty(navigator, 'gpu', { value: { requestAdapter: async () => ({ info: {} }) } }));
  await context.addInitScript(prepare);
  const open = async (path = '/play?from=test') => {
    const page = await context.newPage();
    page.failed = await page.goto(`${origin}${path}`).then(() => null, (error) => error.message);
    return page;
  };
  return { context, open, close: () => context.close() };
}
const title = (page) => () => page.title();
const kept = (page) => () => page.evaluate(() => caches.keys());
// The state of the active worker is not asked: a page in WebKit may go on reading "activating" of a worker
// that already answers. That it answers is checked with the network down.
const registered = (page) => () => page.evaluate(async () => (await navigator.serviceWorker.getRegistrations()).map((one) => (one.active ? 'active' : 'none')));

async function scenarios(browser, engine) {
  [live, network, workerFrom] = [a, 'up', null];
  const [A, B, C] = [await named(a), await named(b), await named(c)];
  const { open, close } = await visitor(browser);

  // The first visit.
  const first = await open();
  await waits('the first visit starts the game', title(first), 'started a');
  await waits('the first visit keeps the build', registered(first), ['active']);
  check('one build is kept', JSON.stringify(await kept(first)()) === JSON.stringify([A]), await kept(first)());
  const addresses = await first.evaluate(async (name) => (await (await caches.open(name)).keys()).map((one) => new URL(one.url).pathname), A);
  check('the page, the code, the paintings, the font and the script are kept, and nothing else', addresses.length === 5 + paintings.length && addresses.includes('/play') && !addresses.some((one) => one.startsWith('/api')), addresses);
  const home = await open('/');
  check('the website is not touched', await home.evaluate(async () => navigator.serviceWorker.controller === null && !(await navigator.serviceWorker.getRegistration())));
  await home.close();

  // Without a network, with a silent one, with a server in error.
  const playing = await open();
  await waits('the worker answers the second visit', () => playing.evaluate(() => Boolean(navigator.serviceWorker.controller)), true);
  const before = stats;
  await playing.evaluate(() => fetch('/api/stats', { method: 'POST', body: '{}' }));
  check('the statistics reach the server', stats === before + 1, stats - before);
  network = 'down';
  const lost = await playing.evaluate(() => fetch('/api/stats', { method: 'POST', body: '{}' }).then(() => 'answered', () => 'failed'));
  check('without a network the statistics are not answered', lost === 'failed', lost);
  for (const [state, words] of [['down', 'without a network'], ['silent', 'with a silent network'], ['error', 'with a server in error']]) {
    network = state;
    const page = await open();
    await waits(`${words} the game starts`, title(page), 'started a');
    await page.close();
  }
  network = 'up';
  await new Promise((done) => setTimeout(done, 500));
  check('nothing was sent later', stats === before + 1, stats - before);

  // A new version while a page is open.
  live = b;
  const second = await open();
  await waits('the new version is played at once', title(second), 'started b');
  await waits('and kept', kept(second), [A, B]);
  await waits('by the new worker', () => second.evaluate(async () => {
    const registration = await navigator.serviceWorker.getRegistration('/play');
    return [Boolean(registration.waiting), Boolean(registration.installing), Boolean(registration.active)];
  }), [false, false, true]);
  check('the page that was open goes on', await playing.title() === 'started a');
  const old = await playing.evaluate(() => fetch(`/v/${'a'.repeat(12)}/hirahira.js`).then((answer) => answer.text()));
  check('with its own files, which are no longer published', old.includes('started a'), old.slice(0, 80));
  network = 'down';
  const offline = await open();
  await waits('without a network the new version starts, whole', title(offline), 'started b');
  network = 'up';
  live = c;
  await offline.reload();
  await waits('one version more, and the oldest goes', kept(offline), [B, C]);

  // A version published by halves: the worker of one build with the page of another.
  workerFrom = d;
  await offline.reload();
  await waits('a version published by halves still plays', title(offline), 'started c');
  await offline.evaluate(async () => (await navigator.serviceWorker.getRegistration('/play')).update().catch(() => {}));
  await waits('and is not kept', () => offline.evaluate(async () => {
    const { installing, waiting } = await navigator.serviceWorker.getRegistration('/play');
    return [Boolean(installing || waiting), await caches.keys()];
  }), [false, [B, C]]);
  workerFrom = null;

  // A page left open: it looks for a new version only after an hour, and never during a game.
  const left = await open();
  await waits('the page left open starts', title(left), 'started c');
  await left.waitForTimeout(3300);
  live = b;
  const lookAgain = (hours) => left.evaluate((forward) => {
    const now = Date.now;
    Date.now = () => now() + forward * 3600000;
    document.dispatchEvent(new Event('visibilitychange'));
  }, hours);
  await lookAgain(0.5);
  await left.waitForTimeout(500);
  check('a page left for half an hour stays', await left.title() === 'started c');
  await left.evaluate(() => dispatchEvent(new CustomEvent('hirahira-begin')));
  await lookAgain(2);
  await left.waitForTimeout(500);
  check('a game being played is not interrupted', await left.title() === 'started c');
  await left.evaluate(() => dispatchEvent(new CustomEvent('hirahira-play', { detail: '{"game":1,"end":true}' })));
  await lookAgain(4);
  await waits('when it has ended, the page left open takes the new version', title(left), 'started b');

  // The way back, when the page left open has asked for its worker too.
  await left.waitForTimeout(3500);
  live = removal;
  const last = await open();
  await waits('with the removal the game starts', title(last), 'started e');
  await waits('the worker removes itself', registered(last), []);
  await waits('and what was kept', kept(last), []);
  check('a page that was open goes on', await playing.title() === 'started a');
  await last.reload();
  await last.waitForTimeout(3500);
  await waits('and it does not come back', registered(last), []);
  // A page of the version before asks for its worker after the removal: at worst it finds the one that has
  // removed itself, which does nothing, and the next opening takes that away too.
  const again = await left.evaluate(() => navigator.serviceWorker.register('/play-worker.js', { scope: '/play' }).then(() => true, (error) => error.message));
  await left.waitForTimeout(1000);
  check('a page of the version before may ask again', again === true, again);
  check('and nothing is kept', (await kept(left)()).length === 0);
  await last.reload();
  await waits('and the next opening leaves nothing', registered(last), []);
  check('the page has no worker', await last.evaluate(() => navigator.serviceWorker.controller === null));
  network = 'down';
  check('without a network there is no game, as before', Boolean((await open()).failed));
  network = 'up';
  await close();

  // Nothing to keep it with.
  live = a;
  const without = await visitor(browser, {}, () => { delete Navigator.prototype.serviceWorker; });
  const bare = await without.open();
  await waits('without service workers the game starts', title(bare), 'started a');
  check('and there are none', await bare.evaluate(() => !('serviceWorker' in navigator)));
  await without.close();
  const refused = await visitor(browser, {}, () => { ServiceWorkerContainer.prototype.register = () => Promise.reject(new Error('refused')); });
  const errors = [];
  const stubborn = await refused.open();
  stubborn.on('pageerror', (error) => errors.push(error.message));
  await waits('if the registration fails the game starts', title(stubborn), 'started a');
  await stubborn.waitForTimeout(3300);
  check('without errors', errors.length === 0, errors);
  await refused.close();
  if (engine === 'chromium') {
    const full = await visitor(browser);
    const page = await full.open('/');
    const cdp = await full.context.newCDPSession(page);
    await cdp.send('Storage.overrideQuotaForOrigin', { origin, quotaSize: 200_000 });
    await page.goto(`${origin}/play`);
    await waits('without room the game starts', title(page), 'started a');
    await page.waitForTimeout(5000);
    check('and nothing is left behind', JSON.stringify([await kept(page)(), await registered(page)()]) === '[[],[]]', [await kept(page)(), await registered(page)()]);
    await cdp.send('Page.enable');
    const { installabilityErrors } = await cdp.send('Page.getInstallabilityErrors');
    const wrong = installabilityErrors.map((one) => one.errorId).filter((one) => one !== 'in-incognito');
    check('the app can be installed from the game', wrong.length === 0, wrong);
    await page.goto(`${origin}/`);
    const fromHome = (await cdp.send('Page.getInstallabilityErrors')).installabilityErrors.map((one) => one.errorId).filter((one) => one !== 'in-incognito');
    check('and from the home page', fromHome.length === 0, fromHome);
    const { errors: odd, data } = await cdp.send('Page.getAppManifest');
    check('the manifest has no errors', odd.length === 0 && JSON.parse(data).start_url === '/play', odd);
    await full.close();
  }
}

// The game itself: kept at the first visit, then opened on today's garden and played with no network.
async function game() {
  const browser = await playwright.chromium.launch({
    channel: 'chromium',
    args: WITH_GPU,
  });
  [live, network, workerFrom] = [dist, 'up', null];
  const context = await browser.newContext({ viewport: { width: 640, height: 480 } });
  const page = await context.newPage();
  let lines = [];
  page.on('console', (message) => message.text().startsWith('HH ') && lines.push(message.text().split(' ').slice(2).join(' ')));
  const said = async (words) => {
    for (let wait = 0; wait < 400; wait += 1) {
      if (lines.some((line) => line.startsWith(words))) return check(`the game says "${words}"`, true);
      await page.waitForTimeout(50);
    }
    return check(`the game says "${words}"`, false, lines);
  };
  await page.goto(`${origin}/play?telemetry`);
  await said('picture');
  await waits('the game is kept', registered(page), ['active']);
  network = 'down';
  await context.setOffline(true);
  lines = [];
  await page.goto(`${origin}/play?telemetry&today`);
  await said('play');
  await said('painting');
  await waits('a reload would open on the pond', async () => new URL(page.url()).search, '');
  await page.keyboard.press('p', { delay: 200 });
  await said('pause on=true');
  await page.keyboard.press('q', { delay: 200 });
  await said('question open=true');
  lines = [];
  const opened = page.waitForEvent('domcontentloaded');
  await page.keyboard.press('y', { delay: 200 }).catch(() => {});
  await opened;
  check('leaving the game without a network opens it on the pond', new URL(page.url()).pathname === '/play', page.url());
  await page.waitForSelector('canvas');
  await browser.close();
}

try {
  for (const engine of engines) {
    where = engine;
    const browser = await playwright[engine].launch();
    await scenarios(browser, engine);
    await browser.close();
  }
  if (engines.includes('chromium')) {
    where = 'the game';
    await game();
  }
} catch (error) {
  failures.push(`${where}: ${error.stack}`);
} finally {
  server.close();
  server.closeAllConnections();
  await rm(work, { recursive: true, force: true });
}
for (const failure of failures) console.error(`FAIL ${failure}`);
console.log(`${passed} passed, ${failures.length} failed in ${performance.now() / 1000 | 0} s`);
process.exit(failures.length ? 1 : 0);
