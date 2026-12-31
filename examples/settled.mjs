// Waits until the system has reported what was written so far. For run.sh, before Vite's dev server starts.
// A busy Mac reports a change after seconds. Vite would take old ones for new, and start the app again in the middle of a check.
import { rmSync, watch, writeFileSync } from 'node:fs';

const NAME = `.settled-${process.pid}`; // Of this run: the last one's can be reported late too.
const PATH = `node_modules/${NAME}`; // In the example's folder. It is reported after everything that was written before it.
const started = Date.now();
const seconds = () => Math.round((Date.now() - started) / 1000);
const watcher = watch('node_modules', (_, name) => name === NAME && done());
const again = setInterval(() => writeFileSync(PATH, String(Date.now())), 1000); // One can come before the watcher is ready.
const limit = setTimeout(() => done(`The system reports no changes of files, after ${seconds()} s. Checks of the development mode can fail.`), 60_000);
writeFileSync(PATH, '');

function done(problem) {
  if (problem) console.log(problem);
  else if (seconds() >= 3) console.log(`Waited ${seconds()} s until the system had reported earlier changes.`);
  clearInterval(again);
  clearTimeout(limit);
  watcher.close();
  rmSync(PATH, { force: true });
}
