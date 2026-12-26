import { Head, Link } from '@inertiajs/react';
import { useState } from 'react';
import { Rsc, type ServerContent } from 'inertia-rsc';

type Props = { contained: ServerContent; fallback: ServerContent; bare: ServerContent; fragile: ServerContent };

/** Slow parts that fail, each contained in another way. */
export default function Failures({ contained, fallback, bare, fragile }: Props) {
  const [clicks, setClicks] = useState(0);
  return (
    <>
      <Head title="Failures" />
      <nav className="topbar">
        <strong>Failures</strong>
        <Link href="/">All venues</Link>
        <button className="layout-counter" onClick={() => setClicks(clicks + 1)}>
          Layout clicks: {clicks}
        </button>
      </nav>
      <section id="contained">
        <Rsc content={contained} />
      </section>
      <section id="fallback">
        <Rsc content={fallback} errorFallback={({ error }) => <p className="error">Not available. Code {error.digest}.</p>} />
      </section>
      <section id="bare">
        <Rsc content={bare} />
      </section>
      <section id="fragile">
        <Rsc content={fragile} />
      </section>
    </>
  );
}
