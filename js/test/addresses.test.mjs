import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';

const root = new URL('../..', import.meta.url).pathname;

/** The lines of `code` that TypeScript refuses, next to these other files. */
function refused(code, files = {}) {
  const folder = mkdtempSync(join(root, 'js/test/.addresses-'));
  try {
    const own = { 'page.tsx': code, ...files, 'tsconfig.json': JSON.stringify({ extends: join(root, 'tsconfig.json'), compilerOptions: { noEmit: true, declaration: false, rootDir: '/', types: [], paths: { 'inertia-rsc/navigation': [join(root, 'js/dist/navigation.d.ts')], 'inertia-rsc/link': [join(root, 'js/dist/link.d.ts')] } }, include: ['./*'] }) };
    for (const [name, text] of Object.entries(own)) writeFileSync(join(folder, name), text);
    execFileSync(process.execPath, [join(root, 'node_modules/typescript/bin/tsc'), '-p', folder], { cwd: folder, encoding: 'utf8', stdio: 'pipe' });
    return [];
  } catch ({ stdout }) {
    const lines = [...stdout.matchAll(/page\.tsx\((\d+),/g)].map(([, line]) => Number(line));
    assert.ok(lines.length > 0, stdout);
    return [...new Set(lines)];
  } finally {
    rmSync(folder, { recursive: true });
  }
}

const CODE = `import Link from 'inertia-rsc/link';
import { type Address, useRouter } from 'inertia-rsc/navigation';
declare const id: number, computed: string;
export const right = [<Link href="/" />, <Link href={\`/movies/\${id}\`} />, <Link href="/?genre=Crime" />, <Link href="#top" />];
export const others = [<Link href="https://laravel.com" />, <Link href="mailto:a@b.be" />, <Link href={computed as Address} />];
export const wrong = <Link href="/movie/7" />;
export const unknown = <Link href={computed} />;
export function Go() {
  const router = useRouter();
  router.push('/movies/7#reviews');
  router.push('/film');
}
`;
const ROUTES = "export {};\ndeclare module 'inertia-rsc/navigation' {\n  interface Addresses {\n    path:\n      | `/`\n      | `/movies/${string}`;\n  }\n}\n";

test('with app-routes.d.ts, TypeScript refuses an address that the app does not have', () => {
  assert.deepEqual(refused(CODE, { 'app-routes.d.ts': ROUTES }), [6, 7, 11]);
});

test('without it, any address will do', () => {
  assert.deepEqual(refused(CODE), []);
});

const QUERIES = `import { href, useRouter } from 'inertia-rsc/navigation';
export const right = [href('/', { page: 2, tags: ['a'] }), href('/', {}), href('/', { order: undefined }), href('/movies/{movie}', { order: 'best' }, { movie: 7 })];
export const text = href('/', { page: '2' });
export const other = href('/', { pages: 2 });
export const sorted = href('/movies/{movie}', { order: 'worst' }, { movie: 7 });
export const without = href('/movies/{movie}', { order: 'best' });
export const misnamed = href('/movies/{movie}', {}, { film: 7 });
export const unknown = href('/ask', {});
export const Go = () => useRouter().push(href('/', { page: 2 }));
export const post = [href('/blog/{post:slug}', {}, { post: 'a' })];
export const key = href('/blog/{post:slug}', {}, { slug: 'a' });
`;
const WITH_QUERIES = ROUTES.replace("${string}`;\n", "${string}`;\n    queries: { '/': Search; '/movies/{movie}': Reviews; '/blog/{post:slug}': Search };\n").replace(
  'export {};',
  "export {};\nexport type Search = { page: number, order: string | null, tags: Array<string> };\nexport type Reviews = { order: 'best' | 'newest' };",
);

test('`href` takes the query that the page reads in Rust', () => {
  assert.deepEqual(refused(QUERIES, { 'app-routes.d.ts': WITH_QUERIES }), [3, 4, 5, 6, 7, 8, 11]);
});

test('without app-routes.d.ts, `href` takes any route and query, and the route still says its parameters', () => {
  assert.deepEqual(refused(QUERIES), [6, 7, 11]);
});

test('`href` writes an address that Laravel reads', async () => {
  const { href } = await import('../dist/navigation.js');
  assert.equal(href('/', {}), '/');
  assert.equal(href('/', { page: 2, full: false, q: 'Tom & Jerry + é' }), '/?page=2&full=false&q=Tom+%26+Jerry+%2B+%C3%A9');
  assert.equal(href('/', { tags: ['a b', 'c,d'] }), '/?tags%5B%5D=a+b&tags%5B%5D=c%2Cd');
  assert.equal(href('/', { q: '', genre: undefined, order: null, tags: [], page: 0 }), '/?page=0');
  assert.equal(href('/', { tags: ['', 'a', null] }), '/?tags%5B%5D=a');
  assert.equal(href('/blog/{post:slug}', {}, { post: 'a b' }), '/blog/a%20b');
  assert.equal(href('/films/{film}/reviews/{review}', { page: 2 }, { film: 'a/b $&', review: 7 }), '/films/a%2Fb%20%24%26/reviews/7?page=2');
  assert.throws(() => href('/films/{film}', {}, { movie: 7 }), /no `film` for \/films\/\{film\}/);
});
