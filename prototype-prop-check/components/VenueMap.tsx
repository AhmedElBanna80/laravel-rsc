// PROTOTYPE. An object prop whose type is imported from another file.
import type { VenueSummary } from './types';

export default function VenueMap({ venue, zoom }: { venue: VenueSummary; zoom: number }) {
  return <div data-zoom={zoom}>{venue.name} ({venue.tags.join(', ')})</div>;
}
