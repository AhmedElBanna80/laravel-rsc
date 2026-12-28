// `<Link>` for `.rsx` files, unless the app has a component of that name. What it takes
// is also listed in crates/inertia-rsc-build/src/manifest.rs.

import { Link as InertiaLink, usePage } from '@inertiajs/react';
import { type ComponentProps, useEffect, useRef, useSyncExternalStore } from 'react';

import { fetchShell, onShells, renewShell, shellOf, visitEnds, visitStarts } from './shells.js';

/** Inertia's own names. */
export type LinkProps = Omit<ComponentProps<'a'>, 'href'> & {
  href: string;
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
};

const never = () => () => {};

/** Inertia's link, or an ordinary one when it leads out of this app. */
export default function Link(props: LinkProps) {
  // What the browser ignores in an address, Inertia would take for part of it.
  const href = props.href.trim().replace(/[\t\n\r]/g, '');
  // `/venues`, `?q=gent`, `#top`. An address with a scheme or a host is compared, but
  // only in the browser: Node does not know the app's own address.
  const relative = !/^([a-z][a-z\d+.-]*:|[\\/]{2})/i.test(href);
  const inside = useSyncExternalStore(never, () => relative || (URL.canParse(href, location.href) && new URL(href, location.href).origin === location.origin), () => relative);
  if (inside && props.prefetch === 'shell') return <ShellLink {...props} href={href} />;
  if (inside) return <InertiaLink {...(props as ComponentProps<typeof InertiaLink>)} href={href} />;
  const { prefetch, cacheFor, replace, preserveScroll, preserveState, viewTransition, ...anchor } = props;
  return <a {...anchor} href={href} />;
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
  const instant = shell && { component: shell.component, pageProps: shell.props, onBefore: visitStarts, onFinish: visitEnds };
  const hover = () => {
    renewShell(href);
    fetchShell(href, version);
  };
  return <InertiaLink {...(props as ComponentProps<typeof InertiaLink>)} {...instant} onMouseEnter={hover} ref={anchor} />;
}
