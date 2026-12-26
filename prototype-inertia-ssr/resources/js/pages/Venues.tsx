import { Head } from '@inertiajs/react';
import { useState } from 'react';

import { Rsc, type ServerContent } from '../rsc';

/**
 * PROTOTYPE. An ordinary Inertia page. The bar at the top is React state owned
 * by this page; everything below it was rendered by Rust from `app/pages.rsx`.
 */
export default function Venues({ query, content }: { query: string; content: ServerContent }) {
  const [clicks, setClicks] = useState(0);
  return (
    <>
      <Head title={query ? `“${query}” · Wedding venues` : 'Wedding venues'} />
      <nav className="topbar">
        <strong>Inertia page (.tsx)</strong>
        <button className="layout-counter" onClick={() => setClicks(clicks + 1)}>
          Layout clicks: {clicks}
        </button>
      </nav>
      <Rsc content={content} />
    </>
  );
}
