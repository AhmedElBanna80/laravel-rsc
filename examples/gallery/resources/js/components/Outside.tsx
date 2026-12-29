import { GoogleAnalytics, GoogleMapsEmbed, GoogleTagManager, sendGAEvent, sendGTMEvent, setConsent, useConsent, YouTubeEmbed } from 'inertia-rsc/third-parties';

/** What comes from others, once the visitor agrees. */
export default function Outside() {
  const { analytics, media } = useConsent();
  const answer = (yes: boolean) => () => setConsent({ analytics: yes, media: yes });
  return (
    <>
      <GoogleAnalytics gaId="G-TEST" />
      <GoogleTagManager gtmId="GTM-TEST" dataLayerName="tags" dataLayer={{ page: 'outside' }} />
      <p className="answers" role="status">{`analytics ${analytics ?? 'not asked'}, media ${media ?? 'not asked'}`}</p>
      <button onClick={answer(true)}>Agree</button>
      <button onClick={answer(false)}>Refuse</button>
      <button onClick={() => (sendGAEvent('event', 'pressed', { value: 1 }), sendGTMEvent({ event: 'pressed' }))}>Count this</button>
      <GoogleMapsEmbed apiKey="KEY" mode="place" q="Gent, Belgium" height={200} />
      <YouTubeEmbed videoid="abc" params="controls=0" height={200} />
    </>
  );
}
