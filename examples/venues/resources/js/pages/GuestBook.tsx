import { Head, Link } from '@inertiajs/react';
import { useState } from 'react';
import { Rsc, type ServerContent } from 'inertia-rsc';

export default function GuestBook({ content }: { content: ServerContent }) {
  const [clicks, setClicks] = useState(0);
  return (
    <>
      <Head title="Guest book" />
      <nav className="topbar">
        <strong>Guest book</strong>
        <Link href="/">All venues</Link>
        <button className="layout-counter" onClick={() => setClicks(clicks + 1)}>
          Layout clicks: {clicks}
        </button>
      </nav>
      <Rsc content={content} errorFallback={<p className="failed">The guest book is closed.</p>} />
    </>
  );
}
