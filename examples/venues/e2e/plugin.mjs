// The Vite plugin: is a new file a client component at once, and are scripts
// and Rust binaries that do not belong together noticed? Run with ../run.sh.
import { readFile, rm, writeFile } from 'node:fs/promises';
import { BASE_URL, check, finish, happens, hydrated, launch, saved, saveUntil, watch } from './support.mjs';

const browser = await launch();
const isList = (response) => decodeURIComponent(response.url()).includes('inertia-rsc:clients');
const DEVELOPMENT = process.env.MODE === 'development';

try {
  if (DEVELOPMENT) {
    const page = await browser.newPage();
    let clients;
    page.on('response', (response) => isList(response) && (clients = response));
    const lists = async (name) => (await clients.text()).includes(name);
    await page.goto(`${BASE_URL}/guest-book`);
    await page.waitForFunction(hydrated('.like'));
    check('the plugin lists the components in the folder', (await lists('LikeButton')) && !(await lists('AddedByCheck')));

    const file = new URL('../resources/js/components/guest-book/AddedByCheck.tsx', import.meta.url);
    const described = async () => JSON.parse(await readFile(new URL('../resources/js/client-props.json', import.meta.url), 'utf8')).components;
    // The page asks for the list again. It listens before the change.
    const listsAfter = (change, right) => {
      let listed;
      const save = () => {
        listed = page.waitForResponse((response) => isList(response), { timeout: 30_000 });
        listed.catch(() => {});
        return change();
      };
      return saveUntil(save, async () => (await happens(listed)) && (await right()));
    };
    try {
      const added = await listsAfter(() => writeFile(file, 'export default function AddedByCheck() {\n  return null;\n}\n'), () => lists('AddedByCheck'));
      check('a new file is a client component without a restart', added > 0, saved(added));
      check('and its props are written down for Rust', (await described()).AddedByCheck?.props.length === 0);
      let props;
      const changed = await saveUntil(
        () => writeFile(file, 'export default function AddedByCheck({ size }: { size: number }) {\n  return size;\n}\n'),
        async (timeout) => {
          for (const end = Date.now() + timeout; Date.now() < end && !props?.length; ) {
            await new Promise((resolve) => setTimeout(resolve, 100));
            props = (await described()).AddedByCheck?.props;
          }
          return props?.length > 0;
        },
      );
      check('also when they change', props?.[0]?.name === 'size' && props[0].type.kind === 'number', saved(changed));
      await page.waitForFunction(hydrated('.like'));
    } finally {
      let first = true;
      const remove = async () => {
        // A file that is gone cannot be removed again: it comes back for a moment.
        if (!first) await writeFile(file, 'export default function AddedByCheck() {\n  return null;\n}\n');
        if (!first) await new Promise((resolve) => setTimeout(resolve, 1000));
        first = false;
        await rm(file, { force: true });
      };
      const removed = await listsAfter(remove, async () => !(await lists('AddedByCheck')) && !(await described()).AddedByCheck);
      check('and a removed file is not one any more', removed > 0, saved(removed));
    }
  } else {
    // A Rust binary with other client components than the scripts.
    const visit = async (times) => {
      const page = await browser.newPage();
      const errors = watch(page);
      let documents = 0;
      await page.route(`${BASE_URL}/`, async (route) => {
        const response = await route.fetch();
        const body = (await response.text()).replace(/("build":")[0-9a-f]{16}/g, documents++ < times ? '$1ffffffffffffffff' : '$&');
        await route.fulfill({ response, body });
      });
      await page.goto(BASE_URL, { waitUntil: 'commit' });
      return { page, errors, documents: () => documents };
    };
    {
      const { page, errors, documents } = await visit(1);
      await happens(page.waitForFunction(() => performance.getEntriesByType('navigation')[0]?.type === 'reload'));
      check('scripts of another build: the page is loaded again', await happens(page.waitForFunction(hydrated('.search'))));
      check('one time, and without an error', documents() === 2 && errors.length === 0, `${documents()} documents ${errors.join(' | ').slice(0, 200)}`);
    }
    {
      const { page, errors, documents } = await visit(9);
      const told = await happens(page.waitForEvent('console', { predicate: (message) => message.text().includes('ffffffffffffffff'), timeout: 20_000 })); // `route.fetch` waits for all slow parts, two times.
      await page.waitForTimeout(500);
      check('if that does not help, an error names both builds', told || errors.some((error) => error.includes('ffffffffffffffff')), errors.join(' | ').slice(0, 200));
      check('and the page is not loaded over and over', documents() === 2, `${documents()} documents`);
    }
  }
} catch (error) {
  check('ran to the end', false, error.message.split('\n')[0]);
} finally {
  await browser.close();
}
finish();
