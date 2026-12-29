import { useEffect, useState } from 'react';

import { GoogleAnalytics, GoogleTagManager, sendGAEvent, sendGTMEvent, setConsent, YouTubeEmbed } from 'inertia-rsc/third-parties';

/** Its effect runs before that of `GoogleAnalytics`. */
function Early() {
  useEffect(() => sendGAEvent('event', 'early'), []);
  return null;
}

/** Several of the same, which come and go. */
export default function OutsideMore() {
  const [counters, setCounters] = useState(['G-1', 'G-2']);
  const [video, setVideo] = useState('one');
  return (
    <>
      <Early />
      {counters.map((id) => (
        <GoogleAnalytics key={id} gaId={id} />
      ))}
      <GoogleTagManager gtmId="GTM-1" gtmScriptUrl="/their/gtm.js" dataLayer={{ page: 'one' }} />
      <GoogleTagManager gtmId="GTM-2" dataLayer={{ page: 'two' }} />
      <button onClick={() => setConsent({ analytics: true })}>Agree</button>
      <button onClick={() => setConsent({ analytics: false })}>Refuse</button>
      <button onClick={() => setCounters(counters.slice(0, -1))}>One counter less</button>
      <button onClick={() => (sendGAEvent('event', 'pressed'), sendGTMEvent({ event: 'pressed' }))}>Count this</button>
      <button onClick={() => setVideo('two')}>Next video</button>
      <YouTubeEmbed videoid={video} height={200} />
    </>
  );
}
