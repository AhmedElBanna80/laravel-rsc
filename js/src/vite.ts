// The Vite plugin: `inertiaRsc()` in vite.config.ts.

import { existsSync } from 'node:fs';
import { basename, dirname, isAbsolute, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { normalizePath, type Logger, type Plugin, type UserConfig, type ViteDevServer } from 'vite';

import { NOTICES } from './notices.js';
import { isRustFile, serveRust } from './rust.js';
import { inWords, overLimit, sizesOf } from './script-sizes.js';
import { componentFiles, describe, isClientFile, write, type Description } from './props/reader.js';

export type InertiaRscOptions = {
  /** The folder given to `client_dir` in `build.rs`. Default: `resources/js/components`. */
  clientDir?: string;
  /** Components whose code the browser fetches only when a page first shows them. */
  lazy?: string[];
  /**
   * How many pages stay as they were when the visitor leaves them, so that what was typed
   * and opened is still there on return. Next.js keeps 3. Default: 0.
   */
  keepPages?: number;
  /**
   * While the connection is gone, visits and actions wait, and go on when it is back.
   * `useOffline` from `inertia-rsc/offline` tells whether that is so. An action whose answer
   * was lost is sent again, as in Next.js. Default: `false`.
   */
  offline?: boolean;
  /**
   * A file whose default export makes the addresses of all pictures of `<Image>`, for a service
   * that resizes them: `({ src, width, quality }) => string`. Like `loaderFile` in Next.js.
   */
  imageLoader?: string;
  /** `useReportWebVitals` also tells what caused each measurement, in `metric.attribution`. */
  webVitalsAttribution?: boolean;
  /**
   * How Vite's dev server starts the Rust app, such as `cargo run -- serve`. It then also
   * builds the app after a change to an `.rsx` or `.rs` file, and starts it again. Pages that
   * are open show the change and keep what was typed.
   */
  serve?: string;
  /**
   * In kB, compressed: the build fails when a page needs more scripts than this, and says which. Counted are the entry file and
   * one thing that is fetched later: a page of Inertia, a component of `lazy`, or what `dynamic` and `import()` name.
   */
  scriptLimit?: number;
};

/**
 * Takes the place of clients.js. A name of its own, because browsers keep files
 * from node_modules for good, and this one changes.
 */
const CLIENTS = '\0inertia-rsc:clients';
/** Takes the place of image-loader.js. */
const LOADER = '\0inertia-rsc:image-loader';
const PACKAGE = normalizePath(fileURLToPath(new URL('.', import.meta.url)));

/**
 * Makes every `.tsx` and `.jsx` file in a folder, and in the folders in it, a client
 * component, named after the file, and keeps `client-props.json` up to date for the Rust build.
 */
export default function inertiaRsc(options: InertiaRscOptions = {}): Plugin {
  const { clientDir = 'resources/js/components', lazy = [], keepPages = 0, offline = false, serve, imageLoader, webVitalsAttribution = false, scriptLimit } = options;
  if (scriptLimit !== undefined && !(scriptLimit > 0)) throw new Error('inertia-rsc: `scriptLimit` is a number of kB, such as 150.');
  let folder: string;
  let root: string;
  let dev: boolean;
  let logger: Logger;
  let props = ''; // The path of client-props.json.
  let description: Description | undefined;
  let watcher: ViteDevServer['watcher'] | undefined;
  const update = () => {
    description = describe(root, folder);
    write(description);
    watcher?.add(description.inputs); // Types can be in files outside the app's folder.
    return description;
  };
  const isClient = (path: string) => {
    const file = normalizePath(relative(folder, path));
    return !file.startsWith('../') && !isAbsolute(file) && isClientFile(file);
  };

  return {
    name: 'inertia-rsc',
    enforce: 'pre', // Before Vite itself finds clients.js.
    config: {
      order: 'post', // After laravel-vite-plugin has set the app's entry files.
      handler: ({ build, optimizeDeps }, { command, isSsrBuild }) => ({
        ...(isSsrBuild && !namesEntry(build) ? { build: { rolldownOptions: { output: { entryFileNames: 'app.js' } } } } : {}),
        // Cargo writes thousands of files there. On macOS the watcher chooses the system's reports before it reads this
        // variable, and then it has no effect.
        server: { watch: { ignored: ['**/target/**'], ...(/^(|0|false)$/i.test(process.env.CHOKIDAR_USEPOLLING ?? '') ? {} : { usePolling: true }) } },
        // A linked package has a node_modules of its own. Two Reacts do not work.
        resolve: { dedupe: ['react', 'react-dom', 'react-server-dom-webpack', '@inertiajs/react', '@inertiajs/core'] },
        optimizeDeps: {
          // Vite looks here for npm packages to prepare. Without the components it
          // would find theirs later, and load the page again.
          entries: [...entryFiles(optimizeDeps?.entries ?? build?.rolldownOptions?.input ?? build?.rollupOptions?.input), `${clientDir}/**/*.{tsx,jsx}`],
          // Prepared in advance, this package would not see the plugin's file.
          exclude: ['inertia-rsc'],
          include: ['react-server-dom-webpack/client.browser', 'react-dom/client', '@inertiajs/react', '@inertiajs/core'],
        },
        ssr: {
          // Built for Node, React's decoder must be in the same file: an import
          // from outside would run before this package has prepared for it.
          noExternal: command === 'build' ? ['inertia-rsc', 'react-server-dom-webpack'] : ['inertia-rsc'],
        },
      }),
    },
    configResolved(config) {
      root = config.root;
      folder = normalizePath(resolve(root, clientDir));
      dev = config.command === 'serve';
      logger = config.logger;
    },
    configureServer(server) {
      server.ws.on(NOTICES, (_, client) => client.send(NOTICES, description?.errors ?? [])); // Each page asks when it opens.
      if (existsSync(folder)) {
        watcher = server.watcher;
        watcher.add(folder); // It may be outside the app's own folder.
        report(server.config.logger, update());
        props = normalizePath(resolve(dirname(folder), 'client-props.json'));
      }
      // Not for the server that Vitest starts, which has no pages.
      if (serve !== undefined && server.httpServer) serveRust(server, serve, props);
    },
    buildStart() {
      if (!dev) description = undefined; // `vite build --watch` builds again.
    },
    resolveId(source, importer) {
      if (!importer || !normalizePath(importer).startsWith(PACKAGE)) return undefined;
      if (source === './clients.js') return CLIENTS;
      if (source === './image-loader.js' && imageLoader !== undefined) return LOADER;
      if (source === 'web-vitals' && webVitalsAttribution) return this.resolve('web-vitals/attribution', importer);
      const node = source === './flight.js' && this.environment.config.consumer === 'server';
      return node ? this.resolve('./flight-node.js', importer) : undefined;
    },
    load(id) {
      if (id === LOADER) {
        const file = resolve(root, imageLoader!);
        if (!existsSync(file)) this.error(`inertia-rsc: the file of \`imageLoader\` does not exist: ${file}`);
        return `export { default as loader } from ${JSON.stringify(normalizePath(file))};`;
      }
      if (id !== CLIENTS) return undefined;
      if (!existsSync(folder) && options.clientDir !== undefined) {
        this.error(`inertia-rsc: the folder of \`clientDir\` does not exist: ${folder}`);
      }
      const files = componentFiles(folder);
      const missing = lazy.filter((name) => !files.has(name));
      if (missing.length > 0) this.error(`inertia-rsc: \`lazy\` names ${missing.join(', ')}, which is not in ${clientDir}.`);
      // In Node all are loaded at once, so that their HTML is part of the page.
      const later = this.environment.config.consumer === 'client' ? lazy : [];
      const { build, errors } = description ?? (files.size > 0 ? update() : { build: '', errors: [] });
      if (!dev && errors.length > 0) {
        this.error(`inertia-rsc: the props of these client components cannot be checked:\n${errors.join('\n')}`);
      }
      const notices = dev && this.environment.config.consumer === 'client' ? NOTICES_MODULE : '';
      return `${notices}${clientsModule(files, later, build, dev)}export const keepPages = ${Number(keepPages)};\nexport const offline = ${Boolean(offline)};\n`;
    },
    generateBundle: {
      order: 'post', // The scripts are as they will be written, and a build over the limit writes none.
      handler(_, bundle) {
        if (this.environment.config.consumer !== 'client') return;
        const sizes = sizesOf(bundle, (module) => {
          if (module.startsWith('__vite-optional-peer-dep')) return undefined; // A package that is not there.
          const path = normalizePath(module.replace(/\?.*$/, ''));
          const inPackage = /.*\/node_modules\/((?:@[^/]+\/)?[^/]+)/.exec(path);
          if (inPackage) return `the package ${inPackage[1]}`;
          return isClient(path) ? `<${basename(path).replace(/\.[^.]+$/, '')}>` : normalizePath(relative(root, path));
        });
        if (sizes.length === 0) return;
        const over = scriptLimit === undefined ? [] : overLimit(sizes, scriptLimit);
        if (over.length > 0) this.error(`inertia-rsc: more scripts than the ${scriptLimit} kB of \`scriptLimit\`:\n${over.join('\n')}`);
        logger.info(inWords(sizes));
      },
    },
    hotUpdate({ type, file, modules, server }) {
      // Tailwind reads these files for the names of classes, and then loads the whole page again.
      // The style sheet alone is enough: rust.ts brings the rest once Rust is compiled.
      if (serve !== undefined && isRustFile(file, normalizePath(root), props)) {
        return [...new Set(modules.flatMap((module) => (module.type === 'asset' ? [...module.importers] : [module])))];
      }
      // Once for each change, although Vite calls this for Node as well. With an
      // error, any file may be the one that was missing.
      const concerns = isClient(file) || description?.inputs.some((input) => normalizePath(input) === file);
      if (this.environment.name === 'client' && (concerns || (description?.errors.length && /\.[tj]sx?$/.test(file)))) {
        report(server.config.logger, update());
        server.ws.send(NOTICES, description!.errors);
      }
      if (type === 'update' || !isClient(file)) return undefined;
      const clients = this.environment.moduleGraph.getModuleById(CLIENTS);
      return clients ? [...modules, clients] : undefined;
    },
  };
}

/**
 * Whether the app says how the files of its build are called. If not, that for Node is `app.js`,
 * also when it is made from `ssr.tsx`: Laravel renders on the server only when it finds that name.
 */
function namesEntry(build: UserConfig['build']): boolean {
  const output = build?.rolldownOptions?.output ?? build?.rollupOptions?.output;
  return Array.isArray(output) || output?.entryFileNames !== undefined;
}

/** Vite's `input` and `entries` can be one path, a list, or paths by name. */
function entryFiles(files: string | string[] | Record<string, string> = []): string[] {
  return typeof files === 'string' ? [files] : Object.values(files);
}

function report(logger: Logger, { errors }: Description): void {
  if (errors.length > 0) {
    logger.warn(`inertia-rsc: Rust does not check the props of these client components until this is fixed:\n${errors.join('\n')}`);
  }
}

/** Only in Vite's dev server, so a build has nothing of it. */
const NOTICES_MODULE = `import { showNotices } from ${JSON.stringify(`${PACKAGE}notices.js`)};
if (import.meta.hot) showNotices(import.meta.hot);
`;

function clientsModule(files: Map<string, string>, lazy: string[], build: string, dev: boolean): string {
  const imports: string[] = [];
  const entries: string[] = [];
  for (const [name, file] of files) {
    const path = JSON.stringify(normalizePath(file));
    if (lazy.includes(name)) {
      entries.push(`${name}: { load: () => import(${path}) }`);
    } else {
      imports.push(`import $${name} from ${path};`);
      entries.push(`${name}: () => $${name}`);
    }
  }
  return `${imports.join('\n')}
export const clients = { ${entries.join(', ')} };
export const build = ${JSON.stringify(build)};
export const dev = ${dev};
`;
}
