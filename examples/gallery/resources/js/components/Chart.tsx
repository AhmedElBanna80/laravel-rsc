import dynamic from 'inertia-rsc/dynamic';
import Script from 'inertia-rsc/script';
import { useState } from 'react';

const Map = dynamic(() => import('../lazy/Map'), { ssr: false, loading: () => <p>Loading the map…</p> });
const Legend = dynamic(() => import('../lazy/Legend'));

export default function Chart() {
  const [state, setState] = useState('waiting');
  return (
    <>
      <Map zoom={3} />
      <Legend />
      <Script src="/scripts/own.js" onReady={() => setState('ready')} />
      <Script src="/scripts/gone.js" onError={() => setState((now) => `${now}, one failed`)} />
      <p className="own">{state}</p>
    </>
  );
}
