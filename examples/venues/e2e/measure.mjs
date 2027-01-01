// The same table as a server component and as an ordinary Inertia page.
// `../run.sh measure` prints a table for docs/measurements.md.
import { copyFileSync, mkdirSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { build } from 'vite';

import { BASE_URL, hydrated, launch } from './support.mjs';

const RUNS = 21;
const median = (times) => times.sort((a, b) => a - b)[times.length >> 1];
const kb = (bytes) => `${(bytes / 1000).toFixed(1)} kB`;
const ms = (time) => `${time.toFixed(1)} ms`;
const sizes = (text) => `${kb(Buffer.byteLength(text))} (${kb(gzipSync(text).length)})`;

/** The middle of the times that `work` takes, after a few runs that do not count. */
async function timed(work) {
  const times = [];
  for (let run = -3; run < RUNS; run++) {
    const started = performance.now();
    const time = (await work()) ?? performance.now() - started;
    if (run >= 0) times.push(time);
  }
  return median(times);
}

/** All scripts of a small app with one page, compressed. */
async function scripts(page) {
  const rsc = page === 'MeasureRsc';
  const code = `
    import { createInertiaApp } from '@inertiajs/react';
    ${rsc ? "import { mountWithServerContent as mount } from 'inertia-rsc';" : "import { hydrateRoot as mount } from 'react-dom/client';"}
    import Page from '/resources/js/pages/${page}.tsx';
    createInertiaApp({ resolve: () => Page, setup: ${rsc ? 'mount' : '({ el, App, props }) => void mount(el, <App {...props} />)'} });`;
  const { default: inertiaRsc } = await import('inertia-rsc/vite');
  // A folder with only the component of this page.
  const folder = 'node_modules/.measure/components';
  mkdirSync(folder, { recursive: true });
  copyFileSync('resources/js/components/FavoriteButton.tsx', `${folder}/FavoriteButton.tsx`);
  const { output } = await build({
    configFile: false,
    logLevel: 'error',
    plugins: [
      ...(rsc ? [inertiaRsc({ clientDir: folder })] : []),
      { name: 'entry', resolveId: (id) => (id === 'entry.tsx' ? '/entry.tsx' : undefined), load: (id) => (id === '/entry.tsx' ? code : undefined) },
    ],
    oxc: { jsx: { runtime: 'automatic' } },
    build: { write: false, rolldownOptions: { input: 'entry.tsx' } },
  });
  return output.reduce((total, { code = '' }) => total + gzipSync(code).length, 0);
}

const browser = await launch();
const lines = [];
const report = (name, plain, rsc) => lines.push(`| ${name} | ${plain} | ${rsc} |`);
const both = async (name, work, show) => report(name, ...[await work('inertia'), await work('rsc')].map(show));
try {
  for (const rows of [10, 1000]) {
    const url = (kind) => `${BASE_URL}/measure/${kind}?rows=${rows}`;
    const document = async (kind) => (await fetch(url(kind))).text();
    const page = await browser.newPage();
    const { version } = JSON.parse((await document('inertia')).match(/<script data-page="app"[^>]*>(.*?)<\/script>/s)[1]);
    const headers = { 'X-Inertia': 'true', 'X-Inertia-Version': version, 'X-Rsc-Visit': '1', 'X-Requested-With': 'XMLHttpRequest' };
    const visit = async (kind) => (await fetch(url(kind), { headers })).text();

    lines.push(`\n**${rows} rows**\n\n| What | Inertia | With server components |\n|---|---|---|`);
    await both('First visit: document (compressed)', document, sizes);
    await both('First visit: until the document has arrived', (kind) => timed(() => document(kind).then(() => undefined)), ms);
    await both('First visit: until React has taken over', (kind) => timed(async () => {
      await page.goto(url(kind));
      return page.evaluate(`new Promise((resolve) => { const look = () => ${hydrated('.favorite')} ? resolve(performance.now()) : setTimeout(look); look(); })`);
    }), ms);
    await both('Navigation: answer (compressed)', visit, sizes);
    await both('Navigation: until the answer has arrived', (kind) => timed(() => visit(kind).then(() => undefined)), ms);
    // The second time, when the scripts of the page are there.
    await both('Navigation: from click to the new rows', (kind) => timed(async () => {
      await page.goto(`${BASE_URL}/measure?to=${encodeURIComponent(new URL(url(kind)).pathname + new URL(url(kind)).search)}`);
      await page.waitForFunction(hydrated('#go'));
      return page.evaluate(async () => {
        const seen = (selector) => new Promise((resolve) => {
          const look = () => (document.querySelector(selector) ? resolve() : new MutationObserver((_, observer) => {
            if (document.querySelector(selector)) resolve(observer.disconnect());
          }).observe(document, { childList: true, subtree: true }));
          look();
        });
        document.querySelector('#go').click();
        await seen('.favorite');
        history.back();
        await seen('#go');
        const started = performance.now();
        document.querySelector('#go').click();
        await seen('.favorite');
        return performance.now() - started;
      });
    }), ms);
    await page.close();
  }
  lines.push('\n**Scripts of an app with only this page, compressed**\n\n| Inertia | With server components |\n|---|---|');
  lines.push(`| ${kb(await scripts('MeasureInertia'))} | ${kb(await scripts('MeasureRsc'))} |`);
} finally {
  await browser.close();
}
console.log(lines.join('\n'));
