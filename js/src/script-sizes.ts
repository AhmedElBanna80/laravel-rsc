// How large are the scripts that a page loads? Told after each build, and an app can set a limit.
import { gzipSync } from 'node:zlib';

/** What is asked of a file of the build. */
export type Chunk = { type: string; code?: string; isEntry?: boolean; isDynamicEntry?: boolean; facadeModuleId?: string | null; imports?: string[]; dynamicImports?: string[] };
/** An entry file of the app, and what is fetched later on top of it. Sizes are in bytes, compressed. */
export type Sizes = { entry: string; size: number; later: { name: string; more: number }[] };

/**
 * Of each entry file, largest additions first. `nameOf` gives the name to show for a module, or nothing for one that is not
 * the app's own, such as a part of a package.
 */
export function sizesOf(bundle: Record<string, Chunk>, nameOf: (module: string) => string | undefined): Sizes[] {
  const compressed = new Map<string, number>();
  const sizeOf = (file: string) => {
    const known = compressed.get(file) ?? gzipSync(bundle[file]!.code ?? '').length;
    compressed.set(file, known);
    return known;
  };
  /** The files that are reached from these, which a browser fetches with them. */
  const reached = (files: string[], ways: (chunk: Chunk) => string[] | undefined) => {
    const found = new Set<string>();
    const look = (file: string) => {
      const chunk = bundle[file]; // None for a module that stays outside the build.
      if (found.has(file) || chunk?.type !== 'chunk') return;
      found.add(file);
      ways(chunk)?.forEach(look);
    };
    files.forEach(look);
    return found;
  };
  const together = (files: Iterable<string>) => [...files].reduce((sum, file) => sum + sizeOf(file), 0);

  const sizes: Sizes[] = [];
  for (const [file, chunk] of Object.entries(bundle)) {
    const entry = chunk.isEntry && chunk.facadeModuleId ? nameOf(chunk.facadeModuleId) : undefined;
    // Laravel's entry files can be style sheets too.
    if (entry === undefined || !/\.[cm]?[jt]sx?$/.test(entry)) continue;
    const first = reached([file], (one) => one.imports);
    const later = [];
    for (const other of reached([file], (one) => [...(one.imports ?? []), ...(one.dynamicImports ?? [])])) {
      const { isDynamicEntry, facadeModuleId } = bundle[other]!;
      const name = isDynamicEntry && facadeModuleId && !first.has(other) ? nameOf(facadeModuleId) : undefined;
      if (name === undefined) continue;
      later.push({ name, more: together([...reached([other], (one) => one.imports)].filter((one) => !first.has(one))) });
    }
    later.sort((a, b) => b.more - a.more || a.name.localeCompare(b.name));
    sizes.push({ entry, size: together(first), later });
  }
  return sizes;
}

/** As Vite counts: 1 kB is 1000 bytes. */
const kB = (bytes: number) => `${(bytes / 1000).toFixed(1)} kB`;
/** So many additions are shown. */
const SHOWN = 10;

export function inWords(sizes: Sizes[]): string {
  const lines = ['inertia-rsc: the scripts of a page, compressed'];
  for (const { entry, size, later } of sizes) {
    lines.push(`${kB(size).padStart(12)}  ${entry}, on every page`);
    for (const { name, more } of later.slice(0, SHOWN)) lines.push(`${`+ ${kB(more)}`.padStart(12)}  ${name}`);
    if (later.length > SHOWN) lines.push(`${' '.repeat(14)}and ${later.length - SHOWN} that add no more than the last`);
  }
  return lines.join('\n');
}

/** What needs more than `limit` kB, in words. */
export function overLimit(sizes: Sizes[], limit: number): string[] {
  return sizes.flatMap(({ entry, size, later }) => {
    if (size > limit * 1000) return [`every page of ${entry} loads ${kB(size)}`];
    return later
      .filter(({ more }) => size + more > limit * 1000)
      .map(({ name, more }) => `a page with ${name} loads ${kB(size + more)}: ${kB(size)} as every page, and ${kB(more)} more`);
  });
}
