// `<Link>` for `.rsx` files, unless the app has a component of that name. What it takes
// is also listed in crates/inertia-rsc-build/src/manifest.rs.

import { Link as InertiaLink } from '@inertiajs/react';
import { type ComponentProps, useSyncExternalStore } from 'react';

/** Inertia's own names. */
export type LinkProps = Omit<ComponentProps<'a'>, 'href'> & {
  href: string;
  /** Fetch the page when the pointer rests on the link. */
  prefetch?: boolean;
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
  if (inside) return <InertiaLink {...props} href={href} />;
  const { prefetch, cacheFor, replace, preserveScroll, preserveState, viewTransition, ...anchor } = props;
  return <a {...anchor} href={href} />;
}
