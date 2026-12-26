import { Head, Link } from '@inertiajs/react';
import { useState } from 'react';
import { Rsc, type ServerContent } from 'inertia-rsc';

/**
 * An ordinary Inertia page. The bar is React state of this page; everything
 * below it was rendered by Rust from `resources/rsx/pages.rsx`.
 */
export default function Venues({ query, content }: { query: string; content: ServerContent }) {
  const [clicks, setClicks] = useState(0);
  return (
    <>
      <Head title={query ? `“${query}” · Wedding venues` : 'Wedding venues'} />
      <nav className="topbar">
        <strong>Inertia page (.tsx)</strong>
        <Link href="/">All venues</Link>
        <Link href="/compare">Compare</Link>
        <Link href="/guest-book">Guest book</Link>
        <Link href="/deferred-content">Deferred</Link>
        <Link href="/failures">Failures</Link>
        <button className="layout-counter" onClick={() => setClicks(clicks + 1)}>
          Layout clicks: {clicks}
        </button>
      </nav>
      <Rsc content={content} />
    </>
  );
}
