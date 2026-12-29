import dynamic from 'inertia-rsc/dynamic';
import Script from 'inertia-rsc/script';
import { useState } from 'react';

const Map = dynamic(() => import('../lazy/Map'), { ssr: false, loading: () => <p>Loading the map…</p> });
const Legend = dynamic(() => import('../lazy/Legend'));

export default function Chart() {
  const [ready, setReady] = useState('waiting');
  const [failed, setFailed] = useState('');
  return (
    <>
      <Map zoom={3} />
      <Legend state={ready} />
      <Script src="/scripts/own.js" onReady={() => setReady('ready')} />
      <Script src="/scripts/gone.js" onError={() => setFailed('one failed')} />
      <p className="own">{ready} {failed}</p>
    </>
  );
}
