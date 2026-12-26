import { Head } from '@inertiajs/react';
import { useState } from 'react';

import { Rsc, type ServerContent } from '../rsc';

/**
 * PROTOTYPE. Two-request loading. `content` comes with the page and shows a
 * loading client component in place of each slow part. `loaded` is an Inertia
 * deferred prop: it is missing at first and arrives in a second request.
 */
export default function Slow({ query, content, loaded }: { query: string; content: ServerContent; loaded?: ServerContent }) {
  const [clicks, setClicks] = useState(0);
  return (
    <>
      <Head title={query ? `“${query}” · Slow page` : 'Slow page'} />
      <nav className="topbar">
        <strong className="request-state">
          {loaded ? 'Second request arrived: slow parts are in' : 'First request only: showing loading components'}
        </strong>
        <button className="layout-counter" onClick={() => setClicks(clicks + 1)}>
          Layout clicks: {clicks}
        </button>
      </nav>
      <Rsc content={loaded ?? content} />
    </>
  );
}
