import { useReportWebVitals } from 'inertia-rsc/web-vitals';
import { useState } from 'react';

export default function Vitals() {
  const [names, setNames] = useState<string[]>([]);
  const [causes, setCauses] = useState<string[]>([]);
  useReportWebVitals((metric) => {
    setNames((now) => [...new Set([...now, metric.name])].sort());
    const { attribution } = metric;
    if (attribution && 'timeToFirstByte' in attribution) setCauses((now) => [...new Set([...now, metric.name])].sort());
  });
  return (
    <>
      <p className="vitals">{names.join(' ')}</p>
      <p className="causes">{causes.join(' ')}</p>
    </>
  );
}
