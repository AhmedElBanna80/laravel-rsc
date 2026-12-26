import { useEffect, useState } from 'react';

/**
 * PROTOTYPE. A client component shown where a slow part of a server component
 * will appear. The running clock shows that it is live React, not static HTML.
 */
export default function Loading({ label }: { label: string }) {
  const [ticks, setTicks] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => setTicks((n) => n + 1), 100);
    return () => clearInterval(timer);
  }, []);

  return (
    <p className="loading" role="status">
      <span className="spinner" aria-hidden="true" />
      <span className="loading-label">{label}</span>
      <span className="elapsed">{(ticks / 10).toFixed(1)} s</span>
    </p>
  );
}
