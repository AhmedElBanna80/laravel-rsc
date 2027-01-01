// Takes a piece of the library, or of an example, away, runs the browser checks of an app, and wants the check for that piece to fail. One that
// still passes proves nothing: it would not notice a fault either. They also run with the whole library, where they must
// pass: one that always fails proves nothing either.
//
//   node scripts/checks-can-fail.mjs            all of them: about 20 minutes on a fast Mac, on port 8000
//   node scripts/checks-can-fail.mjs teams      those whose app or check has this word
//
// It changes the files here and puts them back, so commit your own changes first and make no others meanwhile.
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
    suites: 'errors',
    check: 'trying again: the part is shown',
  },
  {
    without: 'the order of actions',
    file: 'js/src/actions.ts',
    from: 'acting(last.then(() => run(id, body, all)))',
    to: 'acting(run(id, body, all))',
    app: 'venues',
    suites: 'actions',
    check: 'two forms submitted at once are sent one after the other',
  },
  {
    without: 'loading the page when the app is a new version',
    file: 'js/src/actions.ts',
    from: 'if (ignored) location.reload();',
    to: 'if (ignored) return { result: head.result };',
    app: 'venues',
    suites: 'actions',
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
  {
    without: 'taking over the HTML from Node',
    file: 'js/src/mount.tsx',
    from: '  if (!el.hasChildNodes()) {',
    to: '  if (el.isConnected) {',
    app: 'venues',
    suites: 'hydration',
    check: 'hydration keeps server component nodes',
  },
  {
    without: 'rendering a page that Node did not',
    file: 'js/src/mount.tsx',
    from: '    return createRoot(el).render(app);',
    to: '    return;',
    app: 'venues',
    suites: 'hydration',
    check: 'with Node down, a first visit still works',
  },
  {
    without: 'waiting for a page in `keepPages` in the helper `hydrated`',
    file: 'js/src/playwright.ts',
    from: '      if (fiber.tag === ACTIVITY && fiber.memoizedState !== null) return false;\n',
    to: '',
    app: 'movies',
    check: '`hydrated` also waits for what is in a page that can be kept',
  },
  {
    without: 'waiting for slow parts in the helper `streamed`',
    file: 'js/src/playwright.ts',
    from: "if (all || html?.data === '$') return false;",
    to: "if (html?.data === '$') return false;",
    app: 'venues',
    suites: 'streaming',
    check: 'every fallback is replaced',
  },
  {
    without: 'sending the page before its slow parts',
    file: 'crates/inertia-rsc/src/stream.rs',
    from: '    stays_open(&mut parts.headers);\n    Ok(streamed(parts, chunks))',
    to: '    let chunks = stream::iter([chunks.collect::<String>().await]);\n    stays_open(&mut parts.headers);\n    Ok(streamed(parts, chunks))',
    app: 'venues',
    suites: 'streaming',
    check: 'first bytes do not wait for the slow parts',
  },
  {
    without: 'leaving the cookies out of a page that is stored for everyone',
    file: 'crates/inertia-rsc/src/stored.rs',
    from: '        header::SET_COOKIE,\n        header::CONTENT_LENGTH,',
    to: '        header::CONTENT_LENGTH,',
    app: 'gallery',
    suites: 'stored',
    check: 'no cookies with it',
  },
  {
    without: 'making a page that is stored without the first visitor',
    file: 'crates/inertia-rsc/src/stored.rs',
    from: '.filter(|(name, _)| STAY.contains(&name.as_str()));',
    to: '.filter(|(name, _)| STAY.contains(&name.as_str()) || *name == header::COOKIE);',
    app: 'gallery',
    suites: 'stored',
    check: 'the first visitor is not in the page that is stored',
  },
  {
    without: 'telling a CDN that a page waits for the visitor',
    file: 'crates/inertia-rsc/src/stored.rs',
    from: 'left.filter(|_| kept.whole && kept.nonce.is_none())',
    to: 'left.filter(|_| kept.nonce.is_none())',
    app: 'gallery',
    suites: 'cdn',
    check: 'not one with a part for the visitor',
  },
  {
    without: 'telling a CDN that an answer is for one visitor',
    file: 'crates/inertia-rsc/src/stored.rs',
    from: '"private, no-cache, no-store, max-age=0, must-revalidate"',
    to: '"public, s-maxage=60"',
    app: 'gallery',
    suites: 'cdn',
    check: 'the CDN never gives one visitor what is for another',
  },
  {
    without: 'keeping idle connections longer than Rust does',
    file: 'js/src/server.tsx',
    from: '  stayConnected();\n  sayWhichReact',
    to: '  sayWhichReact',
    app: 'venues',
    suites: 'loads',
    check: 'also when Node closes its connections soon',
  },
];

const git = (...words) => spawnSync('git', words, { cwd: ROOT, encoding: 'utf8' }).stdout.trim();

let running;
/** Its output. In a group of its own, so that a stop of this script can end the servers too. */
function run({ app, suites }) {
  // `loads` measures no time in a browser, and with slower parts it sees fewer pages.
  return new Promise((resolve) => {
    const child = running = spawn(`examples/${app}/run.sh`, { cwd: ROOT, env: { ...process.env, MODE: 'production', BROWSER: 'chromium', ...(suites && { SUITES: suites }), ...(suites === 'loads' && { SLOW_PARTS: '1' }) }, detached: true, stdio: ['ignore', 'pipe', 'pipe'] });
    let output = '';
    for (const stream of [child.stdout, child.stderr]) stream.setEncoding('utf8').on('data', (text) => (output += text));
    child.on('close', () => {
      running = undefined;
      resolve(output);
    });
  });
}

/** The line of the check in what an app said. */
const lineOf = (output, { check }) => output.split('\n').find((line) => /^(PASS|FAIL) /.test(line) && line.slice(6).startsWith(check));

let restore = () => {};
/** What the app says without this piece. */
async function runWithout(piece) {
  const file = join(ROOT, piece.file);
  const text = readFileSync(file, 'utf8');
  if (text.split(piece.from).length !== 2) throw new Error(`${piece.file} does not have this exactly once any more: ${piece.from.trim()}`);
  const without = text.replace(piece.from, () => piece.to);
  restore = () => {
    restore = () => {};
    if (readFileSync(file, 'utf8') === without) return writeFileSync(file, text);
    console.log(`${piece.file} was changed meanwhile, so it still lacks ${piece.without}. Put this back: ${piece.from.trim()}`);
  };
  writeFileSync(file, without);
  try {
    return await run(piece);
  } finally {
    restore();
  }
}

function stopWell() {
  for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) {
    process.on(signal, () => {
      restore();
      if (running) process.kill(-running.pid, 'SIGTERM');
      console.log('Stopped. What was built may lack a piece: use the `run.sh` of an example before you start it in another way.');
      process.exit(130);
    });
  }
}

async function main(word = '') {
  if (git('status', '--porcelain')) throw new Error('Commit your changes first: this script changes files, and puts them back as they were.');
  mkdirSync(LOGS, { recursive: true });
  const chosen = PIECES.filter(({ app, check }) => `${app} ${check}`.includes(word));
  if (chosen.length === 0) throw new Error(`No app or check has the word ${word}.`);
  stopWell();
  let proofs = 0;
  // The whole library comes last for each group, so that this is what stays built.
  const groups = Map.groupBy(chosen, ({ app, suites = '' }) => `${app} ${suites}`.trim());
  for (const [name, pieces] of groups) {
    const log = (number, output) => writeFileSync(join(LOGS, `${name} ${number}.log`), output);
    const outputs = [];
    for (const piece of pieces) {
      outputs.push(await runWithout(piece).catch((error) => String(error)));
      log(outputs.length, outputs.at(-1));
    }
    const whole = await run(pieces[0]);
    log('whole', whole);
    for (const [at, piece] of pieces.entries()) {
      const [before, mine] = [lineOf(whole, piece), lineOf(outputs[at], piece)];
      const why = !before?.startsWith('PASS') ? 'it does not pass with the whole library either' : !mine ? 'it did not run' : mine.startsWith('PASS') ? 'it still passes' : '';
      if (!why) proofs++;
      const more = why && `: ${why}, see "target/checks-can-fail/${name} ${before?.startsWith('PASS') ? at + 1 : 'whole'}.log"`;
      console.log(`${why ? 'FAIL' : 'PASS'}  without ${piece.without}: "${piece.check}"${more}  (${piece.app})`);
    }
  }
  console.log(`\n${proofs} of ${chosen.length} checks can fail`);
  process.exitCode = proofs === chosen.length ? 0 : 1;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main(process.argv[2]);
