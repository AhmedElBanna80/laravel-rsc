import { Deferred, Head, Link } from '@inertiajs/react';
import { Rsc, type ServerContent } from 'inertia-rsc';

/** Server content as one of Inertia's deferred props: it comes all at once. */
export default function DeferredContent({ venue, broken }: { venue?: ServerContent; broken?: ServerContent }) {
  return (
    <>
      <Head title="Deferred content" />
      <nav className="topbar">
        <h1>Deferred content</h1>
        <Link href="/">All venues</Link>
      </nav>
      <main>
        <section id="venue">
          <Deferred data="venue" fallback={<p>Loading the venue…</p>}>
            <Rsc content={venue!} />
          </Deferred>
        </section>
        <section id="broken">
          <Deferred data="broken" fallback={<p>Loading…</p>} rescue={<p className="error">Not available.</p>}>
            <Rsc content={broken!} />
          </Deferred>
        </section>
      </main>
    </>
  );
}
