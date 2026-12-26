import { Link } from '@inertiajs/react';

export default function MeasureStart({ to }: { to: string }) {
  return (
    <Link id="go" href={to}>
      Go
    </Link>
  );
}
