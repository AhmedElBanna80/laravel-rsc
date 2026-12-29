// The extension in a real VS Code, with an app whose compiler is a script. Opens a window for some seconds.
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { runTests } from '@vscode/test-electron';

const here = dirname(fileURLToPath(import.meta.url));
const app = mkdtempSync(join(tmpdir(), 'rsx-'));
for (const folder of ['resources/rsx', 'resources/js/components', 'node_modules', '.vscode']) mkdirSync(join(app, folder), { recursive: true });
symlinkSync(join(here, '../../..'), join(app, 'node_modules/inertia-rsc'));
writeFileSync(join(app, 'Cargo.toml'), '');
writeFileSync(join(app, '.vscode/settings.json'), JSON.stringify({ 'rsx.build': 'node cargo.mjs' }));
writeFileSync(join(app, 'cargo.mjs'), "console.error('resources/rsx/page.rsx:2:5: <Card> has no prop `x`');");
writeFileSync(join(app, 'resources/js/components/Card.tsx'), 'export default function Card() {}');
writeFileSync(join(app, 'resources/js/client-props.json'), JSON.stringify({ inputs: { 'components/Card.tsx': '' }, components: { Card: { props: [{ name: 'title', optional: false, type: { kind: 'string' } }] } } }));
writeFileSync(join(app, 'resources/rsx/page.rsx'), 'fn page() -> Node {\n    <Card x="1" />\n    \n}\n');
const data = mkdtempSync(join(tmpdir(), 'vsc-')); // Short: a socket is in it.
try {
  await runTests({
    extensionDevelopmentPath: join(here, '..'),
    extensionTestsPath: join(here, 'suite.cjs'),
    launchArgs: [app, '--disable-extensions', '--disable-workspace-trust', `--user-data-dir=${data}`],
  });
} finally {
  rmSync(app, { recursive: true, force: true });
  rmSync(data, { recursive: true, force: true });
}
