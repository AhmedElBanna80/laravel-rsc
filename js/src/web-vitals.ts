// `next/web-vitals`. Client components import it.

import { useEffect, useRef } from 'react';
import { onCLS, onFCP, onINP, onLCP, onTTFB, type Metric } from 'web-vitals';

export type { Metric };
type Report = (metric: Metric) => void;

/** How the browser measures this page: `LCP`, `INP`, `CLS`, `FCP` and `TTFB`. */
export function useReportWebVitals(report: Report): void {
  const latest = useRef(report);
  useEffect(() => void (latest.current = report));
  // Once, with a function that stays: a listener cannot be taken away again.
  useEffect(() => listen((metric) => latest.current(metric)), []);
}

const listeners = new Set<Report>();
/** What was measured before someone listened. */
const known = new Map<string, Metric>();

function listen(report: Report): () => void {
  if (listeners.size === 0 && known.size === 0) {
    const measured = (metric: Metric) => {
      known.set(metric.id, metric);
      listeners.forEach((listener) => listener(metric));
    };
    for (const on of [onCLS, onFCP, onINP, onLCP, onTTFB]) on(measured);
  }
  listeners.add(report);
  known.forEach(report);
  return () => void listeners.delete(report);
}
