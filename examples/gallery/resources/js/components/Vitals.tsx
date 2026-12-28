import { useReportWebVitals } from 'inertia-rsc/web-vitals';
import { useState } from 'react';

export default function Vitals() {
  const [names, setNames] = useState<string[]>([]);
  useReportWebVitals((metric) => setNames((now) => [...new Set([...now, metric.name])].sort()));
  return <p className="vitals">{names.join(' ')}</p>;
}
