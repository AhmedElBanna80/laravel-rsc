// Pages that the visitor has left stay as they were, as in Next.js: hidden in React's
// `<Activity>`, for when the visitor comes back.

import { usePage } from '@inertiajs/react';
import * as React from 'react';
import { Activity, cloneElement, Component as ReactComponent, isValidElement, useEffect, useRef, useSyncExternalStore, type Context, type ReactElement, type ReactNode } from 'react';

import { arrivedAt } from './announcer.js';
import * as scripts from './clients.js';
import { hasFailed, isOnScreen } from './on-screen.js';
import type { Opened } from './slot-state.js';

const keepPages = scripts.keepPages ?? 0;

type Page = ReturnType<typeof usePage>;
/** Changes when the pages that are hidden must go. */
let round = 0;
const listeners = new Set<() => void>();
const onRound = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

/**
 * Take the hidden pages away, for example because someone else has signed in. This
 * package does it after a form that Inertia sends and an action that redirects.
 */
export function forgetPages(): void {
  round++;
  listeners.forEach((listener) => listener());
}

/** What Inertia's `App` gives to the function that is its child. */
type Given = { Component: unknown; key: number | null; renderPage: () => ReactNode };

/** The props for Inertia's `App`, in the browser and in Node. */
export function keeping<Props extends object>(props: Props): Props {
  return 'children' in props ? props : { ...props, children: render };
}

/** The page itself, whatever is open in a `<Slot>` of it, which has an address of its own. */
function identity({ component, url, props }: Page): { id: string; opened: boolean } {
  const slot = props.$slot as Opened | undefined;
  return { id: `${component} ${(slot?.behind ?? url).replace(/#.*/, '')}`, opened: slot !== undefined };
}

/**
 * Inertia starts a page anew when the visitor goes back to it. When that only opens or closes
 * something in a `<Slot>`, the page stays.
 */
function Same({ page: element }: { page: ReactElement }): ReactNode {
  const page = usePage();
  const { id, opened } = identity(page);
  useEffect(() => arrivedAt(page.url), [page.url]);
  const before = useRef<{ id: string; opened: boolean; given: string | null; key: string | null }>(undefined);
  const stays = before.current?.id === id && (before.current.given === element.key || opened || before.current.opened);
  before.current = { id, opened, given: element.key, key: stays ? before.current!.key : element.key };
  return cloneElement(element, { key: before.current.key });
}

/** Inertia puts layouts around the page. Only the page itself may be hidden: layouts stay. */
function render({ Component, key, renderPage }: Given): ReactNode {
  return (
    <>
      {replace(renderPage(), (element) => element.type === Component && element.key === String(key))}
      <OnScreen />
    </>
  );
}

/** Next to the layouts, not in them: one may show something else when the page fails, or take the page in a prop. */
function OnScreen(): null {
  const page = usePage();
  useEffect(() => isOnScreen(page), [page]);
  return null;
}

/** Leaves the error to whoever is around it, as if this were not there. */
class TellsOfFailure extends ReactComponent<{ children: ReactNode }, { failed?: { error: unknown } }> {
  override state: { failed?: { error: unknown } } = {};
  // Not `componentDidCatch`: that is when something else is on screen.
  static getDerivedStateFromError(error: unknown) {
    hasFailed();
    return { failed: { error } };
  }
  override render(): ReactNode {
    if (this.state.failed) throw this.state.failed.error;
    return this.props.children;
  }
}

function replace(node: ReactNode, isPage: (element: ReactElement) => boolean): ReactNode {
  if (!isValidElement<{ children?: ReactNode }>(node)) return node;
  if (isPage(node)) return <TellsOfFailure>{keepPages > 0 && pageContext() ? <Pages page={node} /> : <Same page={node} />}</TellsOfFailure>;
  const { children } = node.props;
  if (!Array.isArray(children)) {
    const inner = replace(children, isPage);
    return inner === children ? node : cloneElement(node, undefined, inner);
  }
  const inner = children.map((child: ReactNode) => replace(child, isPage));
  return inner.every((child, at) => child === children[at]) ? node : cloneElement(node, undefined, ...inner);
}

type Kept = {
  id: string;
  /** Inertia's key for it. Another one means that the page starts anew. */
  given: string | null;
  key: number;
  opened: boolean;
  page: Page;
  element: ReactElement;
  /** Higher is later. */
  used: number;
};

function Pages({ page: element }: { page: ReactElement }): ReactNode {
  const page = usePage();
  useEffect(() => arrivedAt(page.url), [page.url]);
  const now = useSyncExternalStore(onRound, () => round, () => 0);
  const all = useRef<{ kept: Kept[]; count: number; shown: Kept | undefined; round: number }>({ kept: [], count: 0, shown: undefined, round: now }).current;
  if (all.round !== now) {
    all.round = now;
    all.kept = all.kept.filter((kept) => kept === all.shown);
  }
  const { id, opened } = identity(page);
  const before = all.shown;
  let shown: Kept | undefined;
  if (before?.given === element.key || (before?.id === id && (opened || before.opened))) {
    shown = before; // The same page: a reload, or a visit with `preserveState`.
    // The visitor was at this address before, and would now have it twice.
    all.kept = all.kept.filter((kept) => kept === before || kept.id !== id);
  } else if (before?.id !== id) {
    shown = all.kept.find((kept) => kept.id === id); // Back again.
  } else {
    all.kept = all.kept.filter((kept) => kept !== before); // Anew, as Inertia was asked to.
  }
  if (shown === undefined) all.kept.push((shown = { key: ++all.count } as Kept));
  if (shown !== before) shown.used = ++all.count;
  Object.assign(shown, { id, opened, given: element.key, page, element: cloneElement(element, { key: 'page' }) });
  all.shown = shown;
  if (all.kept.length > keepPages + 1) {
    const oldest = all.kept.reduce((a, b) => (b.used < a.used ? b : a));
    all.kept = all.kept.filter((kept) => kept !== oldest);
  }
  const PageContext = pageContext()!;
  // Always in the same order: an element that moves in the document loses its scroll position.
  return all.kept.map((kept) => (
    <Activity key={kept.key} mode={kept === shown ? 'visible' : 'hidden'}>
      {/* A hidden page must not see the props of another one. */}
      <PageContext value={kept.page}>{kept.element}</PageContext>
    </Activity>
  ));
}

type Internals = { H: { use: (context: unknown) => unknown } | null };
let found: Context<Page> | null | undefined;

/** The context that `usePage` reads. Inertia does not export it, so this sees which one it is. */
function pageContext(): Context<Page> | null {
  if (found !== undefined) return found;
  found = null;
  const internals = (React as unknown as Record<string, Internals | undefined>).__CLIENT_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE;
  if (internals) {
    const before = internals.H;
    try {
      internals.H = { use: (context) => ((found = context as Context<Page>), {}) };
      usePage();
    } catch {
      found = null;
    } finally {
      internals.H = before;
    }
  }
  if (!found) console.warn('inertia-rsc: `keepPages` does not work with this version of React or Inertia.');
  return found;
}
