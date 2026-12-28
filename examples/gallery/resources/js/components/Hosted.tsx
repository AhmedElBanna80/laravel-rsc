import Image from 'inertia-rsc/image';

/** A picture from a service that resizes them itself. */
export default function Hosted() {
  return <Image id="hosted" src="/images/dunes.jpg" width={300} height={200} alt="Dunes" loader={({ src, width, quality }) => `${src}?width=${width}&quality=${quality ?? 'auto'}`} />;
}
