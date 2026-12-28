// Lighthouse on the three websites (docs/plans/site.md, section 2): performance, accessibility, best
// practices, SEO and the Core Web Vitals a laboratory can measure. LCP and CLS are the real ones; INP
// needs a person who touches the page, and Total Blocking Time stands in for it.
//
// Usage: make lighthouse                                      the committed pages, as in CI
//        make lighthouse URL="https://hirahira.keepcalm.fun/ https://…"   pages already online
// or, after npm ci in web/smoke and in web/lighthouse:  node web/lighthouse/lighthouse.mjs [--desktop] [address…]
//
// One page at a time, on a simulated phone with a slow network: two together would slow each other
// down. The time a page takes depends on how busy the computer is, so a page that misses a limit of
// speed is measured twice more, and its median counts. The rest does not change from a run to the next.
// It leaves the whole reports in web/lighthouse/reports, and exits with 1 if a page misses a limit.
import { appendFile, mkdir, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:net';
import { fileURLToPath } from 'node:url';
import lighthouse, { desktopConfig, generateReport } from 'lighthouse';
import { chromium } from '../smoke/node_modules/playwright/index.mjs';
import { serve } from '../smoke/serve.mjs';

const desktop = process.argv.includes('--desktop');
const addresses = process.argv.slice(2).filter((one) => !one.startsWith('--'));
const reports = fileURLToPath(new URL('reports/', import.meta.url));

// The least score of each category, and the most of each measure (P1, P2, P3, P4, A1, S1).
const SCORES = { performance: 90, accessibility: 95, 'best-practices': 95, seo: 100 };
const MEASURES = { 'largest-contentful-paint': 2500, 'cumulative-layout-shift': 0.1, 'total-blocking-time': 200 };
const SPEED = ['performance', 'largest-contentful-paint', 'total-blocking-time'];

async function committed() {
  const pages = [];
  for (const [site, paths] of [['site', ['/', '/app', '/statistics', '/flowers/sakura', '/status']], ['amiga', ['/', '/play']], ['msx', ['/', '/play']]]) {
    const server = await serve(fileURLToPath(new URL(`../${site}`, import.meta.url)));
    for (const path of paths) pages.push({ name: `${site} ${path}`, url: `http://127.0.0.1:${server.address().port}${path}` });
  }
  return pages;
}

const free = () => new Promise((done) => {
  const server = createServer().listen(0, '127.0.0.1', () => {
    const { port } = server.address();
    server.close(() => done(port));
  });
});

const port = await free();
const browser = await chromium.launch({ args: [`--remote-debugging-port=${port}`] });

async function measure(url) {
  const { lhr } = await lighthouse(url, {
    port,
    logLevel: 'silent',
    // The anonymous statistics count players, not this.
    blockedUrlPatterns: ['*/api/stats*'],
  }, desktop ? desktopConfig : undefined);
  if (lhr.runtimeError) throw new Error(`${url}: ${lhr.runtimeError.message}`);
  // A page that asks not to be indexed has no score as a page to find.
  const hidden = lhr.audits['is-crawlable'].score === 0 && /\/(status|play)$/.test(url);
  const values = {};
  for (const name of Object.keys(SCORES)) if (!(hidden && name === 'seo')) values[name] = Math.round(lhr.categories[name].score * 100);
  for (const name of Object.keys(MEASURES)) values[name] = lhr.audits[name].numericValue;
  return { values, lhr };
}
const missed = (values) => Object.keys(values).filter((name) => (name in SCORES ? values[name] < SCORES[name] : values[name] > MEASURES[name]));
const middle = (numbers) => numbers.sort((one, two) => one - two)[1];

const rows = [];
const failures = [];
try {
  await rm(reports, { recursive: true, force: true });
  await mkdir(reports, { recursive: true });
  for (const { name, url } of addresses.length ? addresses.map((url) => ({ name: url, url })) : await committed()) {
    const { values, lhr } = await measure(url);
    if (missed(values).some((one) => SPEED.includes(one))) {
      const runs = [values, (await measure(url)).values, (await measure(url)).values];
      for (const one of SPEED) values[one] = middle(runs.map((run) => run[one]));
    }
    await writeFile(`${reports}${name.replace(/^https?:\/\//, '').replace(/[^\w.]+/g, '-').replace(/-$/, '')}.html`, generateReport(lhr, 'html'));
    rows.push([name, ...Object.keys(SCORES).map((one) => values[one] ?? 'n/a'), `${(values['largest-contentful-paint'] / 1000).toFixed(1)} s`,
      values['cumulative-layout-shift'].toFixed(3), `${Math.round(values['total-blocking-time'])} ms`]);
    for (const one of missed(values)) {
      const why = one in SCORES ? lhr.categories[one].auditRefs.filter(({ id, weight }) => weight > 0 && lhr.audits[id].score !== null && lhr.audits[id].score < 0.9).map(({ id }) => id) : [];
      failures.push(`${name}: ${one} is ${values[one]}, the limit is ${SCORES[one] ?? MEASURES[one]}${why.length ? ` (${why.join(', ')})` : ''}`);
    }
  }
} finally {
  await browser.close();
}

const heads = ['page', 'performance', 'accessibility', 'best practices', 'SEO', 'LCP', 'CLS', 'TBT'];
const wide = heads.map((head, at) => Math.max(head.length, ...rows.map((row) => String(row[at]).length)));
for (const row of [heads, ...rows]) console.log(row.map((cell, at) => String(cell).padEnd(wide[at])).join('  ').trimEnd());
for (const failure of failures) console.error(`FAIL ${failure}`);
if (process.env.GITHUB_STEP_SUMMARY) {
  const table = [heads, heads.map(() => '---'), ...rows].map((row) => `| ${row.join(' | ')} |`);
  await appendFile(process.env.GITHUB_STEP_SUMMARY, `### Lighthouse, ${desktop ? 'desktop' : 'mobile'}\n\n${table.join('\n')}\n${failures.map((one) => `\n- ${one}`).join('')}\n`);
}
process.exit(failures.length ? 1 : 0);
