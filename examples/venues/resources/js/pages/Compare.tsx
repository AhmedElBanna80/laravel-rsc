import { Head, Link, router } from '@inertiajs/react';
import { Rsc, type ServerContent } from 'inertia-rsc';

const failed = <p className="error">This venue cannot be shown right now.</p>;

/** Two pieces of server content on one page. Each streams on its own. */
export default function Compare({ left, right }: { left: ServerContent; right: ServerContent }) {
  return (
    <>
      <Head title="Compare venues" />
      <nav className="topbar">
        <strong>Compare</strong>
        <Link href="/">All venues</Link>
        <button onClick={() => router.reload()}>Refresh</button>
      </nav>
      <main className="page grid compare">
        <Rsc content={left} errorFallback={failed} />
        <Rsc content={right} errorFallback={failed} />
      </main>
    </>
  );
}
