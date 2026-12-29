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
