// The Vite plugin: `inertiaRsc()` in vite.config.ts.

import { existsSync, readdirSync } from 'node:fs';
import { parse, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { normalizePath, type Plugin } from 'vite';

export type InertiaRscOptions = {
  /** The folder given to `client_dir` in `build.rs`. Default: `resources/js/components`. */
  clientDir?: string;
  /** Components whose code the browser fetches only when a page first shows them. */
  lazy?: string[];
};

/**
 * Takes the place of clients.js. A name of its own, because browsers keep files
 * from node_modules for good, and this one changes.
 */
const CLIENTS = '\0inertia-rsc:clients';
const PACKAGE = normalizePath(fileURLToPath(new URL('.', import.meta.url)));

/** Makes every `.tsx` and `.jsx` file in a folder a client component, named after the file. */
export default function inertiaRsc(options: InertiaRscOptions = {}): Plugin {
  const { clientDir = 'resources/js/components', lazy = [] } = options;
  let folder: string;
  let dev: boolean;
  const isClient = (path: string) => normalizePath(parse(path).dir) === folder && componentName(path) !== undefined;

  return {
    name: 'inertia-rsc',
    enforce: 'pre', // Before Vite itself finds clients.js.
    config: {
      order: 'post', // After laravel-vite-plugin has set the app's entry files.
      handler: ({ build, optimizeDeps }, { command }) => ({
        // A linked package has a node_modules of its own. Two Reacts do not work.
        resolve: { dedupe: ['react', 'react-dom', 'react-server-dom-webpack', '@inertiajs/react'] },
        optimizeDeps: {
          // Vite looks here for npm packages to prepare. Without the components it
          // would find theirs later, and load the page again.
          entries: [...entryFiles(optimizeDeps?.entries ?? build?.rolldownOptions?.input ?? build?.rollupOptions?.input), `${clientDir}/*.{tsx,jsx}`],
          // Prepared in advance, this package would not see the plugin's file.
          exclude: ['inertia-rsc'],
          include: ['react-server-dom-webpack/client.browser', 'react-dom/client', '@inertiajs/react'],
        },
        ssr: {
          // Built for Node, React's decoder must be in the same file: an import
          // from outside would run before this package has prepared for it.
          noExternal: command === 'build' ? ['inertia-rsc', 'react-server-dom-webpack'] : ['inertia-rsc'],
        },
      }),
    },
    configResolved(config) {
      folder = normalizePath(resolve(config.root, clientDir));
      dev = config.command === 'serve';
    },
    configureServer(server) {
      server.watcher.add(folder); // It may be outside the app's own folder.
    },
    resolveId(source, importer) {
      return source === './clients.js' && importer && normalizePath(importer).startsWith(PACKAGE) ? CLIENTS : undefined;
    },
    load(id) {
      if (id !== CLIENTS) return undefined;
      if (!existsSync(folder) && options.clientDir !== undefined) {
        this.error(`inertia-rsc: the folder of \`clientDir\` does not exist: ${folder}`);
      }
      const files = new Map(
        (existsSync(folder) ? readdirSync(folder) : []).flatMap((file) => {
          const name = componentName(file);
          return name === undefined ? [] : [[name, `${folder}/${file}`] as const];
        }),
      );
      const missing = lazy.filter((name) => !files.has(name));
      if (missing.length > 0) this.error(`inertia-rsc: \`lazy\` names ${missing.join(', ')}, which is not in ${clientDir}.`);
      // In Node all are loaded at once, so that their HTML is part of the page.
      const later = this.environment.config.consumer === 'client' ? lazy : [];
      return clientsModule(files, later, dev);
    },
    hotUpdate({ type, file, modules }) {
      if (type === 'update' || !isClient(file)) return undefined;
      const clients = this.environment.moduleGraph.getModuleById(CLIENTS);
      return clients ? [...modules, clients] : undefined;
    },
  };
}

/** Vite's `input` and `entries` can be one path, a list, or paths by name. */
function entryFiles(files: string | string[] | Record<string, string> = []): string[] {
  return typeof files === 'string' ? [files] : Object.values(files);
}

/** `SearchBox` for `SearchBox.tsx`. Nothing for a file that cannot be a tag in `.rsx`. */
function componentName(file: string): string | undefined {
  const { name, ext } = parse(file);
  return /^\.[tj]sx$/.test(ext) && /^[A-Z][A-Za-z0-9_]*$/.test(name) ? name : undefined;
}

function clientsModule(files: Map<string, string>, lazy: string[], dev: boolean): string {
  const imports: string[] = [];
  const entries: string[] = [];
  for (const [name, file] of files) {
    const path = JSON.stringify(file);
    if (lazy.includes(name)) {
      entries.push(`${name}: { load: () => import(${path}) }`);
    } else {
      imports.push(`import $${name} from ${path};`);
      entries.push(`${name}: () => $${name}`);
    }
  }
  return `${imports.join('\n')}
export const clients = { ${entries.join(', ')} };
export const build = ${JSON.stringify(buildId([...files.keys()]))};
export const dev = ${dev};
`;
}

/** As `build_id` in the crate `inertia-rsc-build`: FNV-1a over the sorted names. */
export function buildId(names: string[]): string {
  let hash = 0xcbf29ce484222325n;
  for (const byte of new TextEncoder().encode(names.sort().map((name) => `${name}\n`).join(''))) {
    hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
  }
  return hash.toString(16).padStart(16, '0');
}
