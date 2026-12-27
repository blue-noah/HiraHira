// Presses every key of the browser game in the game itself and reads what it did from the telemetry
// (`/play?telemetry`). The keys are those the game's own table exports for the site (`keys.web` in
// site/data/game.json, from crates/hirahira_controls): a key or an action added there without a check
// here fails the test. It also checks that the pause is told and undone.
//
// Usage: node web/smoke/keys.mjs [dist folder]      (scripts/build-web.sh makes web/dist)
import { readFile } from 'node:fs/promises';
import { chromium } from 'playwright';
import { serve } from './serve.mjs';

const folder = process.argv[2] ?? new URL('../dist', import.meta.url).pathname;
const { keys } = JSON.parse(await readFile(new URL('../../site/data/game.json', import.meta.url), 'utf8'));
// The key with each label, as the browser names it: a label that is not here is a letter.
const CODES = { '←': 'ArrowLeft', '→': 'ArrowRight', '↑': 'ArrowUp', '↓': 'ArrowDown', Esc: 'Escape', Enter: 'Enter', Space: 'Space' };
const code = label => CODES[label] ?? `Key${label}`;

const server = await serve(folder);
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', ...(process.platform === 'linux' ? ['--use-webgpu-adapter=swiftshader', '--enable-features=Vulkan'] : [])],
});
const failures = [];
let pressed = 0;

// A page with a game in play, and what its telemetry says.
async function game() {
  const page = await (await browser.newContext({ viewport: { width: 640, height: 480 } })).newPage();
  const lines = [];
  // The browser refuses a painting, as Chromium on Linux does now and then: the game must go on.
  await page.addInitScript(() => {
    const copy = globalThis.GPUQueue?.prototype.copyExternalImageToTexture;
    let copies = 0;
    if (copy) GPUQueue.prototype.copyExternalImageToTexture = function (...given) {
      copies += 1;
      if (copies === 2) throw new TypeError('refused by the test');
      return copy.apply(this, given);
    };
  });
  page.on('console', message => message.text().startsWith('HH ') && lines.push(message.text()));
  // What the game says when something is wrong: a refused painting does not stop it, a panic does.
  page.on('console', message => message.type() === 'error' && console.error(`the page says: ${message.text()}`));
  let stopped = null;
  page.on('pageerror', error => { stopped = error.message; });
  // The first line after `from` that has `words`.
  const said = async (words, from) => {
    for (let wait = 0; wait < (from ? 60 : 400); wait += 1) {
      const line = lines.slice(from).find(line => line.split(' ').slice(2).join(' ').startsWith(words));
      if (line) return line;
      await page.waitForTimeout(50);
    }
    return null;
  };
  // Presses the key, long enough for a slow frame, and expects the telemetry to say `words`.
  const press = async (key, words, name) => {
    if (stopped) throw new Error(`the game stopped: ${stopped}`);
    const from = lines.length;
    await page.keyboard.down(code(key));
    const line = words && await said(words, from);
    await page.keyboard.up(code(key));
    if (name) pressed += 1;
    if (words && !line) failures.push(`${name ?? key}: "${words}" was not said, but ${JSON.stringify(lines.slice(from))}`);
    return line;
  };
  // Holds a key of the game and lets it go: the next one must find no button held.
  const hold = async (key, button, name) => {
    const from = lines.length;
    await press(key, `buttons held=${button}`, name);
    if (!await said('buttons held=none', from)) failures.push(`${name}: the button stayed held`);
  };
  await page.goto(`http://127.0.0.1:${server.address().port}/play?telemetry`);
  if (!await said('picture', 0)) throw new Error(`the game drew nothing: ${JSON.stringify(lines)}`);
  // The pond tells its own keys, and the page's would cover them: they come when the game begins.
  const opacity = () => page.locator('#hint').evaluate(hint => Number(getComputedStyle(hint).opacity));
  if (await opacity() !== 0) failures.push("the page's keys are over the pond");
  await press('Enter', 'play');
  for (let wait = 0; wait < 60 && await opacity() === 0; wait += 1) await page.waitForTimeout(50);
  if (await opacity() === 0) failures.push("the page's keys do not come when the game begins");
  return { page, press, hold };
}

// What each key of an action must do: `place` is 0, or 1 for the right or down of a direction.
const checks = {
  move: ({ hold }, key, place, name) => hold(key, ['left', 'right'][place], name),
  rotate_clockwise: ({ hold }, key, _, name) => hold(key, 'clockwise', name),
  rotate_counter_clockwise: ({ hold }, key, _, name) => hold(key, 'counterclockwise', name),
  soft_drop: ({ hold }, key, _, name) => hold(key, 'drop', name),
  async pause({ press }, key, _, name) {
    await press(key, 'pause on=true', name);
    await press(key, 'pause on=false', `${name}, to resume`);
  },
  async sound({ press }, key, _, name) {
    await press(key, 'sound on=false', name);
    await press(key, 'sound on=true', `${name}, again`);
  },
  async open_menu({ press }, key, _, name) {
    await press(key, 'menu open=true', name);
    await press('Esc', 'menu open=false');
  },
  async choose_row({ press }, key, place, name) {
    await press('Esc', 'menu open=true');
    // The menu opens on its last row: one above it has a row on each side.
    await press('↑', 'marker on=');
    await press(key, 'marker on=', name);
    await press('Esc', 'marker on=none');
  },
  async change_value({ press }, key, place, name) {
    // The menu remembers its row: up to the blossoms, the row in the middle of its values.
    let row = await press('Esc', 'marker on=');
    while (row && !row.includes('=Blossoms')) row = await press('↑', 'marker on=');
    await press(key, 'settings are=', name);
    await press('Esc', 'marker on=none');
  },
  async confirm({ press }, key, _, name) {
    await press('Q', 'question open=true');
    await press('↓', 'marker on=No');
    await press(key, 'question open=false', name);
  },
  async back({ press }, key, _, name) {
    await press('Esc', 'menu open=true');
    await press(key, 'menu open=false', name);
  },
  async no({ press }, key, _, name) {
    await press('Q', 'question open=true');
    await press(key, 'question open=false', name);
  },
  async quit({ press }, key, _, name) {
    await press(key, 'question open=true', name);
    await press('N', 'question open=false');
  },
  // Yes leaves the game for the site's home page: each key has a game of its own.
  async yes(_, key, __, name) {
    const { page, press } = await game();
    await press('Q', 'question open=true');
    await press(key, null, name);
    await page.waitForURL(url => !url.pathname.startsWith('/play'), { timeout: 10_000 })
      .catch(() => failures.push(`${name}: the game was not left`));
    await page.context().close();
  },
};

try {
  const playing = await game();
  for (const [action, ways] of Object.entries(keys.web)) {
    if (!checks[action]) {
      failures.push(`${action}: no check for this action`);
      continue;
    }
    for (const way of ways) {
      for (const [place, key] of way.entries()) await checks[action](playing, key, place, `${action} with ${key}`);
    }
  }
} catch (error) {
  failures.push(error.message);
} finally {
  await browser.close();
  server.close();
}
for (const failure of failures) console.error(`FAIL ${failure}`);
console.log(`${pressed} keys pressed, ${failures.length} failures`);
process.exitCode = failures.length ? 1 : 0;
