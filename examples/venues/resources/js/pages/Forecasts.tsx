import { Head, router } from '@inertiajs/react';
import { Rsc, type ServerContent } from 'inertia-rsc';

export default function Forecasts({ content }: { content: ServerContent }) {
  return (
    <>
      <Head title="Forecast" />
      <button className="refresh" onClick={() => router.reload()}>Refresh</button>
      <Rsc content={content} errorFallback={({ error }) => <p className="error">No forecast. Code {error.digest}.</p>} />
    </>
  );
}
