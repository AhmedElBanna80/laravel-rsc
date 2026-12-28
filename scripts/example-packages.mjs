// Some tests read the client components of examples/venues, whose types are in its packages.
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const folder = fileURLToPath(new URL('../examples/venues', import.meta.url));
if (!existsSync(`${folder}/node_modules/inertia-rsc`)) {
  console.log('Installing the packages of examples/venues…');
  const { status } = spawnSync('npm', ['ci', '--no-audit', '--no-fund'], { cwd: folder, stdio: 'inherit', shell: process.platform === 'win32' });
  process.exitCode = status ?? 1;
}
