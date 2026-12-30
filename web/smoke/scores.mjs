// Two tabs share the high scores: while one plays, the other writes a row, and both rows stay. Plays
// a season to its end, with the drop held, and types the initials.
//
// Usage: node web/smoke/scores.mjs [dist folder]      (scripts/build-web.sh makes web/dist)
import { chromium } from 'playwright';
import { WITH_GPU } from './gpu.mjs';
import { serve } from './serve.mjs';

const KEY = 'hirahira-scores';
const folder = process.argv[2] ?? new URL('../dist', import.meta.url).pathname;
const server = await serve(folder);
const browser = await chromium.launch({
  channel: 'chromium',
  args: WITH_GPU,
});
const failures = [];
const expect = (right, what) => { console.log(`${right ? 'ok  ' : 'FAIL'} ${what}`); if (!right) failures.push(what); };

try {
  const page = await (await browser.newContext({ viewport: { width: 200, height: 320 } })).newPage();
  const lines = [];
  page.on('console', message => message.text().startsWith('HH ') && lines.push(message.text()));
  const said = async (words, from, seconds) => {
    for (let wait = 0; wait < seconds * 20; wait += 1) {
      if (lines.slice(from).some(line => line.includes(words))) return true;
      await page.waitForTimeout(50);
    }
    return false;
  };
  const kept = () => page.evaluate(key => localStorage.getItem(key), KEY);
  await page.goto(`http://127.0.0.1:${server.address().port}/play?telemetry`);
  expect(await said('picture', 0, 20), 'the game draws');
  await page.keyboard.press('Enter', { delay: 100 });
  expect(await said('pause on=false', 0, 10), 'the game begins');
  // A season that ends without points leaves no row: then the next one.
  const from = lines.length;
  await page.keyboard.down('ArrowDown');
  expect(await said('scores open=true', from, 240), 'a season ends and enters the table');
  await page.keyboard.up('ArrowDown');

  const other = await page.context().newPage();
  await other.route('**/other-tab', route => route.fulfill({ contentType: 'text/html', body: '' }));
  await other.goto(`http://127.0.0.1:${server.address().port}/other-tab`);
  await other.evaluate(key => {
    const text = localStorage.getItem(key) ?? '# HiraHira high scores.\nversion = 1\n'
      + [2, 3, 4, 5, 6].map(blossoms => `blossoms-${blossoms} = []\n`).join('');
    localStorage.setItem(key, text.replaceAll(/^(blossoms-\d) = .*$/gm, '$1 = ["BOB 999999"]'));
  }, KEY);
  await other.close();
  await page.bringToFront();
  for (let letter = 0; letter < 3; letter += 1) {
    await page.keyboard.press('Enter', { delay: 150 });
    await page.waitForTimeout(300);
  }
  let text = await kept();
  for (let wait = 0; wait < 100 && !/"AAA \d+"/.test(text); wait += 1) {
    await page.waitForTimeout(50);
    text = await kept();
  }
  expect(/"BOB 999999", "AAA \d+"\]/.test(text), 'the row of this tab enters below that of the other');
  expect(text.match(/BOB/g)?.length === 5, 'and the other tables keep theirs');
  if (failures.length) console.log(text);
} catch (error) {
  failures.push(error.message);
  console.error(error.message);
} finally {
  await browser.close();
  server.close();
}
process.exitCode = failures.length ? 1 : 0;
