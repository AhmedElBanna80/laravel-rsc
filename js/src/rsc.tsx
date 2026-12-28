import { usePage } from '@inertiajs/react';
import { startTransition, use, useEffect, useState, useSyncExternalStore, type ReactNode } from 'react';

import { seen } from './cdn.js';
import * as scripts from './clients.js';
import { decode, isDecoded, isServerContent, needsRequest, requestTree, type ServerContent, type Tree } from './decoder.js';
import { Contain, type ErrorFallback, type ErrorInfo } from './error-boundary.js';
import { askForOwnPage, isVisiting, onShells } from './shells.js';

/** An Inertia prop made by `rsc.render(...)` in Rust. What is in it may change. */
export type PublicContent = { readonly $rsc: number };
export type RscProps = {
  content: PublicContent;
  /**
   * Shown in place of the content when it fails and no `ErrorBoundary` in it
   * takes care of that. A function gets the error and a way to try again.
   * Default: nothing, or the error while Vite's dev server runs.
   */
  errorFallback?: ErrorFallback;
};

/** Shows server content that a Rust handler rendered. */
export function Rsc({ content, errorFallback }: RscProps): ReactNode {
  return (
    <Contain tried={content} fallback={errorFallback === undefined && scripts.dev ? details : errorFallback}>
      <Content content={content} />
    </Contain>
  );
}

function Content({ content }: { content: PublicContent }): ReactNode {
  if (!isServerContent(content)) {
    throw new Error('<Rsc> needs a prop made by `rsc.render(...)` in Rust.');
  }
  // Node renders in one pass and cannot wait for a decode that starts now.
  if (typeof document === 'undefined' && !isDecoded(content)) {
    throw new Error(
      'This server content was not decoded before Node rendered the page. Use `renderPages` from `inertia-rsc/server` in ssr.tsx, and pass the content as a top-level page prop.',
    );
  }
  return <Shown content={content} />;
}

/** What the console has said about this already. */
const said = new Set<string>();

/** For the developer: the old page stays on screen while the server waits. */
function warnOfWait({ url, waited }: ServerContent): void {
  if (!waited) return;
  const path = url.replace(/\?.*/, '');
  const parts = waited.parts.join(', ');
  if (said.has(path + parts)) return;
  said.add(path + parts);
  console.warn(
    `inertia-rsc: ${path} could show nothing for ${waited.ms} ms, until this was ready: ${parts}. Put a <Suspense> around it, or \`#[use_cache]\` above it when it is the same for everyone. If the page is to wait: \`rsc.instant(false).render(…)\`.`,
  );
}

type Version = { content: ServerContent; tree: Tree; hold?: () => () => void };

function Shown({ content }: { content: ServerContent }): ReactNode {
  const { props, version } = usePage();
  const [shown, setShown] = useState<Version>(() => ({ content, tree: decode(content) }));
  // The same page again: a reload, or a refresh after a change. As in Next.js,
  // what is on screen stays until the new version is there.
  const again = content !== shown.content && content.url === shown.content.url && !shown.content.shell;
  const refreshing = again && needsRequest(content);
  // A stored page is on screen, and this is the visitor's own one, which has more.
  const fills = content !== shown.content && shown.content.stored === true && content.url === shown.content.url;
  // The page itself is on its way. If it does not come, the slow parts are asked for here.
  const visiting = useSyncExternalStore(onShells, isVisiting, () => false);
  const waits = content.shell === true && visiting;

  useEffect(() => {
    seen(content);
    warnOfWait(content);
  }, [content]);

  useEffect(() => {
    if (waits) return;
    if (!needsRequest(content)) {
      const show = () => setShown((now) => (now.content === content ? now : { content, tree: decode(content) }));
      if (fills) startTransition(show);
      else show();
      return;
    }
    if (content.stored) return askForOwnPage(content);
    let current = true;
    const { tree, ended, leave, hold } = requestTree(content, props, version);
    // In a transition, so that React does not go back to a fallback for a part
    // that is on screen.
    const show = () => current && startTransition(() => setShown({ content, tree, hold }));
    // A refresh waits for all of it, so that a failure changes nothing.
    if (refreshing) ended.then(show, reportError);
    else tree.then(show, show);
    return () => {
      current = false;
      leave();
    };
  }, [content, waits]);

  // While a newer version is on its way, this one is still on screen and may
  // still be receiving slow parts of its own.
  useEffect(() => shown.hold?.(), [shown]);

  return use(content === shown.content || refreshing || fills ? shown.tree : decode(content));
}

/** While you develop, a failure is also visible on the page. */
function details({ error }: ErrorInfo): ReactNode {
  return <pre style={{ color: '#b00020', whiteSpace: 'pre-wrap' }}>{`This server content failed: ${error.message}`}</pre>;
}
