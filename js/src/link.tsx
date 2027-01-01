// `<Link>` for `.rsx` files, unless the app has a component of that name. What it takes
// is also listed in crates/inertia-rsc-build/src/manifest.rs.

import { Link as InertiaLink, router, usePage } from '@inertiajs/react';
import { type ComponentProps, useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';

import type { Address } from './navigation.js';
import { LinkContext } from './link-status.js';
import { isActing, onActions } from './long-list.js';
import { fetchShell, isStored, onShells, OWN, renewShell, shellOf, visitEnds, visitStarts } from './shells.js';
import { openIn } from './slots.js';
import { transition } from './transition.js';

export { useLinkStatus } from './link-status.js';

/** Inertia's own names. */
export type LinkProps = Omit<ComponentProps<'a'>, 'href'> & {
  href: Address;
  /**
   * `true`: fetch the page when the pointer rests on the link. `'shell'`: fetch what is
   * ready at once when the link scrolls into view, and show that without waiting.
   */
  prefetch?: boolean | 'shell';
  /** How long a page that was fetched in advance is used, such as `1m`. */
  cacheFor?: string;
  replace?: boolean;
  preserveScroll?: boolean;
  preserveState?: boolean;
  viewTransition?: boolean;
  /** Animate the change of page, with these types for `:active-view-transition-type(...)`. */
  transitionTypes?: string[];
  /**
   * The name of a `<Slot>`: the content of the page is shown in it, for example in a dialog,
   * and this page stays. The address changes all the same.
   */
  into?: string;
  /**
   * For the next rows of a long list: the link is followed when it is nearly in view, and the page stays where it is.
   * The address comes from Rust's `LongList`. A click does the same.
   */
  whenVisible?: boolean;
  /** In a client component: called before the visit, which `preventDefault()` stops. */
  onNavigate?: (event: { preventDefault: () => void }) => void;
};

type Visit = { id: unknown };
type Events = Partial<Record<'onStart' | 'onFinish', (visit: Visit) => void>> & { onBefore?: (visit: Visit) => boolean | void };

const never = () => () => {};

function isOfThisApp(href: string): boolean {
  try {
    return new URL(href, location.href).origin === location.origin;
  } catch {
    return false; // `https://[` is no address.
  }
}

/** Inertia's link, or an ordinary one when it leads out of this app. */
export default function Link(props: LinkProps) {
  // What the browser ignores in an address, Inertia would take for part of it.
  const href = props.href.trim().replace(/[\t\n\r]/g, '');
  // `/venues`, `?q=gent`, `#top`. An address with a scheme or a host is compared, but
  // only in the browser: Node does not know the app's own address.
  const relative = !/^([a-z][a-z\d+.-]*:|[\\/]{2})/i.test(href);
  const inside = useSyncExternalStore(never, () => relative || isOfThisApp(href), () => relative);
  if (inside && props.into !== undefined) return <SlotLink {...props} into={props.into} href={href} />;
  if (inside && props.whenVisible) return <MoreLink {...props} href={href} />;
  if (inside && props.prefetch === 'shell') return <ShellLink {...props} href={href} />;
  if (inside) return <PageLink {...props} href={href} />;
  const { prefetch, cacheFor, replace, preserveScroll, preserveState, viewTransition, transitionTypes, into, whenVisible, onNavigate, ...anchor } = props;
  return <a {...anchor} href={href} />;
}

/** Asks `onNavigate`, if there is one, whether the visit may go on. */
function allowed(onNavigate: LinkProps['onNavigate']): boolean {
  let goes = true;
  onNavigate?.({ preventDefault: () => void (goes = false) });
  return goes;
}

/** Inertia's link, with what `useLinkStatus` and Next.js's own options need. */
function PageLink({ onNavigate, transitionTypes, into: _, whenVisible: _when, children, events = {}, ...props }: LinkProps & { events?: Events & object; ref?: unknown }) {
  // Another click starts another visit, and the first one ends after that.
  const [running, setRunning] = useState<unknown>();
  const status = useMemo(() => ({ pending: running !== undefined }), [running !== undefined]);
  return (
    <LinkContext value={status}>
      <InertiaLink
        {...(props as ComponentProps<typeof InertiaLink>)}
        {...events}
        {...transition(transitionTypes)}
        onBefore={(visit: Visit) => (allowed(onNavigate) ? events.onBefore?.(visit) : false)}
        onStart={(visit: Visit) => setRunning(visit.id)}
        onFinish={(visit: Visit) => {
          setRunning((now: unknown) => (now === visit.id ? undefined : now));
          events.onFinish?.(visit);
        }}
      >
        {children}
      </InertiaLink>
    </LinkContext>
  );
}

/** See slots.tsx. A click that opens a new tab is left to the browser. */
function SlotLink({ prefetch, cacheFor, replace = false, preserveScroll, preserveState, viewTransition, transitionTypes, into, whenVisible, onNavigate, onClick, children, ...anchor }: LinkProps & { into: string }) {
  const [pending, setPending] = useState(false);
  const status = useMemo(() => ({ pending }), [pending]);
  const { version } = usePage();
  const click = useCallback(
    (event: Parameters<NonNullable<typeof onClick>>[0]) => {
      onClick?.(event);
      const elsewhere = event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || (anchor.target && anchor.target !== '_self') || 'download' in anchor;
      if (event.defaultPrevented || elsewhere) return;
      event.preventDefault();
      if (!allowed(onNavigate)) return;
      setPending(true);
      void openIn(into, anchor.href, version, { replace, ...transition(transitionTypes) }).finally(() => setPending(false));
    },
    [into, anchor.href, version, replace, onNavigate, onClick],
  );
  return (
    <LinkContext value={status}>
      <a {...anchor} {...(pending && { 'data-loading': '' })} onClick={click}>
        {children}
      </a>
    </LinkContext>
  );
}

/** How far below the screen the next rows are asked for, so that they are there in time. */
const AHEAD = '400px';

function MoreLink({ prefetch: _, ...props }: LinkProps) {
  const anchor = useRef<HTMLAnchorElement>(null);
  const { url } = usePage();
  const acting = useSyncExternalStore(onActions, isActing, () => false);
  const { href } = props;
  useEffect(() => {
    const [next, now] = [new URL(href, location.href), new URL(url, location.href)];
    // An action is running. Or another page is open in a `<Slot>` of this one, and has the address now.
    if (acting || next.pathname !== now.pathname) return;
    // The rows have come, and are shown once the slow parts are there too.
    if (next.search === now.search) return;
    const link = anchor.current!;
    let cancel: (() => void) | undefined;
    const observer = new IntersectionObserver(
      (seen) => {
        if (cancel || !seen.at(-1)!.isIntersecting) return;
        // Next to whatever the visitor does, which it must not stop.
        router.visit(href, {
          async: true,
          replace: true,
          preserveScroll: true,
          preserveState: true,
          onCancelToken: (token: { cancel: () => void }) => void (cancel = token.cancel),
          // Inertia's link sets this for its own visits only.
          onStart: () => link.setAttribute('data-loading', ''),
          onFinish: () => {
            link.removeAttribute('data-loading');
            cancel = undefined; // When it failed: again once the link comes back into view, or with a click.
          },
        });
      },
      { rootMargin: `0px 0px ${AHEAD}` },
    );
    observer.observe(link);
    return () => {
      observer.disconnect();
      cancel?.();
    };
  }, [href, url, acting]);
  return <PageLink replace preserveScroll preserveState {...props} ref={anchor} />;
}

/**
 * A visit that Inertia calls instant: it shows the component and props that it is given,
 * and then those of the page itself.
 */
function ShellLink({ prefetch: _, ...props }: LinkProps) {
  const anchor = useRef<HTMLAnchorElement>(null);
  const { url: here, version } = usePage();
  const { href } = props;
  const shell = useSyncExternalStore(onShells, () => shellOf(href), () => undefined);
  useEffect(() => {
    if (shell || !anchor.current) return;
    let cancel: (() => void) | undefined;
    const observer = new IntersectionObserver((seen) => {
      cancel?.();
      if (seen.at(-1)!.isIntersecting) return void (cancel = fetchShell(href, version));
      cancel = undefined;
      renewShell(href);
    });
    observer.observe(anchor.current);
    return () => {
      observer.disconnect();
      cancel?.();
    };
  }, [shell, href, version, here]);
  const instant = shell && { component: shell.component, pageProps: shell.props, onBefore: visitStarts, onFinish: visitEnds, ...(isStored(shell) && { headers: OWN }) };
  const events = (instant ?? {}) as Events;
  const hover = () => {
    renewShell(href);
    fetchShell(href, version);
  };
  return <PageLink {...props} events={events} onMouseEnter={hover} ref={anchor} />;
}
