import { Link } from '@inertiajs/react';

export default function MeasureStart({ to }: { to: string }) {
  return (
    <main>
      <h1>Measure</h1>
      <Link id="go" href={to}>
        Go
      </Link>
    </main>
  );
}
