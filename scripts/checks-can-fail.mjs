// Takes a piece of the library away, runs the browser checks of an app, and wants the check for that piece to fail. One that
// still passes proves nothing: it would not notice a fault either.
//
//   node scripts/checks-can-fail.mjs            all of them: about 15 minutes, on port 8000
//   node scripts/checks-can-fail.mjs teams      those whose app or check has this word
//
// It changes the files here and puts them back, so commit your own changes first.
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const LOGS = join(ROOT, 'target/checks-can-fail');

/** `from` is there exactly once. `check`: how the name of the check that must fail starts. `app` is a folder in examples. */
export const PIECES = [
  {
    without: 'stopping older rows when an action starts',
    file: 'js/src/link.tsx',
    from: '      cancel?.();\n    };\n  }, [href, url, acting]);',
    to: '    };\n  }, [href, url, acting]);',
    app: 'teams',
    check: 'an action meanwhile is not undone by the older answer',
  },
  {
    without: 'asking again when an action was faster than an answer',
    file: 'js/src/http.ts',
    from: 'isPartial(config) ? upToDate(ask, config) : ask(config)',
    to: 'ask(config)',
    app: 'teams',
    check: 'an older answer does not undo what one has done oneself',
  },
  {
    without: 'the name of this page for the broadcast',
    file: 'js/src/actions.ts',
    from: "      ...(socketId.resolve() && { 'X-Socket-Id': socketId.resolve()! }),\n",
    to: '',
    app: 'teams',
    check: 'the one who added it does not fetch the page again',
  },
  {
    without: 'showing a refresh of the same page',
    file: 'js/src/rsc.tsx',
    from: '} else if (refreshing) ended.then(show, reportError);',
    to: '} else if (refreshing) ended.catch(reportError);',
    app: 'venues',
    check: 'trying again: the part is shown',
  },
  {
    without: 'the order of actions',
    file: 'js/src/actions.ts',
    from: 'acting(last.then(() => run(id, body, all)))',
    to: 'acting(run(id, body, all))',
    app: 'venues',
    check: 'two forms submitted at once are sent one after the other',
  },
  {
    without: 'loading the page when the app is a new version',
    file: 'js/src/actions.ts',
    from: 'if (ignored) location.reload();',
    to: 'if (ignored) return { result: head.result };',
    app: 'venues',
    check: 'when the app has a new version, the page is loaded again',
  },
  {
    without: 'forgetting pages that were fetched before an action',
    file: 'js/src/actions.ts',
    from: "    else if (isOutdated(page.url)) router.reload({ onSuccess: isNew });\n",
    to: '',
    app: 'teams',
    check: 'back after an action: a page without slow parts has the change',
  },
  {
    without: 'looking why the model stopped',
    file: 'examples/movies/src/ask.rs',
    from: 'if answer.finish_reason == FinishReason::Stop =>',
    to: 'if answer.finish_reason != FinishReason::Error =>',
    app: 'movies',
    check: 'an answer that the model could not end is not kept',
  },
  {
    without: 'an answer for a link whose page has no file',
    file: 'js/src/files.ts',
    from: "  if (headers.Purpose === 'prefetch') return",
    to: "  if (headers.Purpose === 'prefetch') throw new Error('no file');\n  if (headers.Purpose === '') return",
    app: 'docs',
    check: 'a page without a file for visits is loaded by the browser, at the first click',
  },
  {
    without: 'showing the shell that was fetched in advance',
    file: 'js/src/shells.ts',
    from: 'shells.get(pageUrl(href));',
    to: 'shells.get(`${pageUrl(href)}?`);',
    app: 'gallery',
    suites: 'stored',
    check: 'a prefetched one is there at once',
  },
  {
    without: 'waiting for the consent of the visitor',
    file: 'js/src/third-parties.tsx',
    from: '  return consent === false || answers[consent] === true;',
    to: '  return consent === false || answers !== undefined;',
    app: 'gallery',
    suites: 'outside',
    check: 'before an answer nothing is asked of others',
  },
];

const git = (...words) => spawnSync('git', words, { cwd: ROOT, encoding: 'utf8' }).stdout.trim();

/** Its output. In a group of its own, so that a stop of this script reaches the servers too. */
function run({ app, suites }) {
  return new Promise((resolve) => {
    const child = spawn(`examples/${app}/run.sh`, { cwd: ROOT, env: { ...process.env, MODE: 'production', BROWSER: 'chromium', ...(suites && { SUITES: suites }) }, stdio: ['ignore', 'pipe', 'pipe'] });
    let output = '';
    for (const stream of [child.stdout, child.stderr]) stream.setEncoding('utf8').on('data', (text) => (output += text));
    child.on('close', () => resolve(output));
  });
}

async function main(word = '') {
  if (git('status', '--porcelain')) throw new Error('Commit your changes first: this script changes files, and puts them back as they were.');
  mkdirSync(LOGS, { recursive: true });
  const chosen = PIECES.filter(({ app, check }) => `${app} ${check}`.includes(word));
  if (chosen.length === 0) throw new Error(`No app or check has the word ${word}.`);
  let proofs = 0;
  for (const [at, piece] of chosen.entries()) {
    const file = join(ROOT, piece.file);
    const text = readFileSync(file, 'utf8');
    if (text.split(piece.from).length !== 2) {
      console.log(`FAIL  ${piece.file} does not have this exactly once any more: ${piece.from.trim()}`);
      continue;
    }
    const restore = () => writeFileSync(file, text);
    const stop = () => (restore(), process.exit(130));
    for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, stop);
    let output;
    try {
      writeFileSync(file, text.replace(piece.from, () => piece.to));
      output = await run(piece);
    } finally {
      restore();
      for (const signal of ['SIGINT', 'SIGTERM']) process.off(signal, stop);
    }
    writeFileSync(join(LOGS, `${at + 1}.log`), output);
    const said = output.split('\n').filter((line) => /^(PASS|FAIL) /.test(line));
    const failed = said.filter((line) => line.startsWith('FAIL'));
    const mine = said.find((line) => line.slice(6).startsWith(piece.check));
    const noticed = mine?.startsWith('FAIL') ?? false;
    if (noticed) proofs++;
    const why = noticed ? '' : mine ? ': it still passes' : `: it did not run, see target/checks-can-fail/${at + 1}.log`;
    console.log(`${noticed ? 'PASS' : 'FAIL'}  without ${piece.without}: "${piece.check}"${why}  (${piece.app}, ${failed.length} of ${said.length} failed)`);
  }
  console.log(`\n${proofs} of ${chosen.length} checks can fail`);
  process.exitCode = proofs === chosen.length ? 0 : 1;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main(process.argv[2]);
