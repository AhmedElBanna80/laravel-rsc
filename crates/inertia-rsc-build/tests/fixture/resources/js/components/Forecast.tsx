// Promises, which the component reads with React's `use`.
import { use, type ReactNode } from 'react';

import type { VenueSummary } from '../types';

type Props = {
  venues: Promise<VenueSummary[]>;
  best: Promise<VenueSummary | null>;
  visitors?: Promise<number>;
  tone?: Promise<'info' | 'warning'>;
  note?: Promise<ReactNode>;
  extra?: Promise<unknown>;
};

export default function Forecast({ venues, best, visitors }: Props) {
  return (
    <p>
      {use(venues).length} {use(best)?.name} {visitors && use(visitors)}
    </p>
  );
}
