// PROTOTYPE, EXPERIMENT (struct copy). Object props in every position: alone,
// nested, in a list, optional and nullable.
import type { VenueDetail, VenueSummary } from './types';

type Props = {
  detail: VenueDetail;
  similar: VenueSummary[];
  previous?: VenueSummary;
  next: VenueSummary | null;
};

export default function VenueCard({ detail, similar, previous, next }: Props) {
  return (
    <div>
      {detail.displayName}, {detail.address.city} ({similar.length} similar)
      {previous?.name} {next?.name}
    </div>
  );
}
