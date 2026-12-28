// Compares docs/nextjs-audit.md with the documentation of Next.js: which App Router pages are
// new, and which are gone. Run it with `node scripts/nextjs-pages.mjs`.
import { readFileSync } from 'node:fs';

const audit = readFileSync(new URL('../docs/nextjs-audit.md', import.meta.url), 'utf8');
// The tables before this one name features, not pages.
const table = audit.slice(audit.indexOf('## Every page\n'));
const listed = new Set([...table.matchAll(/^\| `([^`]+)` \|/gm)].map(([, page]) => page));
const answer = await fetch('https://nextjs.org/docs/llms.txt');
if (!answer.ok) throw new Error(`nextjs.org answered with status ${answer.status}`);
const pages = new Set([...(await answer.text()).matchAll(/https:\/\/nextjs\.org\/docs\/([^\s)\]#]+)/g)].map(([, page]) => page.replace(/\.md$/, '')).filter((page) => !/^pages(\/|$)/.test(page)));
if (pages.size < 200) throw new Error(`Only ${pages.size} pages were found: has the list another form now?`);
const added = [...pages].filter((page) => !listed.has(page));
const gone = [...listed].filter((page) => !pages.has(page));
added.forEach((page) => console.log(`not in the audit: https://nextjs.org/docs/${page}`));
gone.forEach((page) => console.log(`no longer in Next.js's list: ${page}`));
console.log(`${pages.size} pages, ${added.length} new, ${gone.length} gone`);
process.exitCode = added.length + gone.length > 0 ? 1 : 0;
