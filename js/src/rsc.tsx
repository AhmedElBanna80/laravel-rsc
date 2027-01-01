import { usePage } from '@inertiajs/react';
import { startTransition, use, useEffect, useReducer, useRef, useState, useSyncExternalStore, type ReactNode } from 'react';

import { seen } from './cdn.js';
import { seenFile } from './files.js';
import * as scripts from './clients.js';
import { decode, isDecoded, isServerContent, needsRequest, requestTree, type ServerContent, type Tree } from './decoder.js';
import { Contain, type ErrorFallback, type ErrorInfo } from './error-boundary.js';
import { pageOf } from './long-list.js';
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
export function Rsc(props: RscProps): ReactNode {
  return <Safely {...props} />;
}

/** `stays`: until other content can be shown, what is on screen stays. Without it React decides, and a page as a whole waits. */
export function Safely({ content, errorFallback, stays = false }: RscProps & { stays?: boolean }): ReactNode {
  return (
    <Contain tried={content} fallback={errorFallback === undefined && scripts.dev ? details : errorFallback}>
      <Content content={content} stays={stays} />
    </Contain>
  );
}

function Content({ content, stays }: { content: PublicContent; stays: boolean }): ReactNode {
  if (!isServerContent(content)) {
    throw new Error('<Rsc> needs a prop made by `rsc.render(...)` in Rust.');
  }
  // Node renders in one pass and cannot wait for a decode that starts now.
  if (typeof document === 'undefined' && !isDecoded(content)) {
    throw new Error(
      'This server content was not decoded before Node rendered the page. Use `renderPages` from `inertia-rsc/server` in ssr.tsx, and pass the content as a top-level page prop.',
    );
  }
  return <Shown content={content} stays={stays} />;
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

/** Can React show it now, without waiting? */
function isReady(tree: Tree): boolean {
  tree.then(nothing, nothing); // The decoder reads it when someone asks.
  const { status } = tree as { status?: string };
  return status === 'fulfilled' || status === 'rejected';
}
const nothing = () => {};

function Shown({ content, stays }: { content: ServerContent; stays: boolean }): ReactNode {
  const { props, version } = usePage();
  const [shown, setShown] = useState<Version>(() => ({ content, tree: decode(content) }));
  // The same page again: a reload, or a refresh after a change. As in Next.js,
  // what is on screen stays until the new version is there. So it does while a long list grows.
  const same = pageOf(content.url) === pageOf(shown.content.url);
  const again = content !== shown.content && same && !shown.content.shell;
  const refreshing = again && needsRequest(content);
  // A stored page is on screen, and this is the visitor's own one, which has more.
  const fills = content !== shown.content && shown.content.stored === true && content.url === shown.content.url;
  // React would hide what is on screen for 300 ms, though decoding takes a moment.
  const [, drawAgain] = useReducer((times: number) => times + 1, 0);
  const decoding = stays && content !== shown.content && !isReady(decode(content));
  // The page itself is on its way. If it does not come, the slow parts are asked for here.
  const visiting = useSyncExternalStore(onShells, isVisiting, () => false);
  const waits = content.shell === true && visiting;

  useEffect(() => {
    seen(content);
    seenFile(content);
    warnOfWait(content);
  }, [content]);

  useEffect(() => {
    if (!decoding) return;
    let current = true;
    // No transition: that would wait for the slow parts, which are asked for once this is shown.
    const show = () => current && drawAgain();
    decode(content).then(show, show);
    return () => void (current = false);
  }, [content, decoding]);

  useEffect(() => {
    if (waits || decoding) return;
    if (!needsRequest(content)) {
      const show = () => setShown((now) => (now.content === content ? now : { content, tree: decode(content) }));
      if (fills) startTransition(show);
      else show();
      return;
    }
    if (content.stored) return askForOwnPage(content);
    let current = true;
    let { tree, ended, leave, hold } = requestTree(content, props, version);
    // In a transition, so that React does not go back to a fallback for a part
    // that is on screen.
    const show = () => current && startTransition(() => setShown({ content, tree, hold }));
    // A refresh waits for all of it, so that a failure changes nothing.
    if (refreshing && content.url !== shown.content.url) {
      // More rows of a long list. The address says that they are there, so they are asked for once more.
      const again = () => {
        leave();
        // In a moment, when the request that has failed is forgotten.
        setTimeout(() => {
          if (!current) return;
          ({ tree, ended, leave, hold } = requestTree(content, props, version));
          ended.then(show, reportError);
        });
      };
      ended.then(show, again);
    } else if (refreshing) ended.then(show, reportError);
    else tree.then(show, show);
    return () => {
      current = false;
      leave();
    };
  }, [content, waits, decoding]);

  // While a newer version is on its way, this one is still on screen and may
  // still be receiving slow parts of its own.
  useEffect(() => shown.hold?.(), [shown]);

  // Not always `shown`: that comes after the first look at other content. Going back would show what was left once more,
  // when Inertia brings the page a second time, as a copy that has to be decoded too.
  const onScreen = useRef(shown.tree);
  const tree = decoding ? onScreen.current : content === shown.content || refreshing || fills ? shown.tree : decode(content);
  useEffect(() => void (onScreen.current = tree), [tree]);
  return use(tree);
}

/** While you develop, a failure is also visible on the page, whatever colour that has. */
function details({ error }: ErrorInfo): ReactNode {
  return <pre style={{ color: '#b00020', background: '#fff', whiteSpace: 'pre-wrap' }}>{`This server content failed: ${error.message}`}</pre>;
}
