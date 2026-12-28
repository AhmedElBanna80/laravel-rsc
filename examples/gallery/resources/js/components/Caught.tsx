import { catchError } from 'inertia-rsc/error-boundary';
import type { ReactNode } from 'react';

export default catchError<{ title: string; children: ReactNode }>(({ title }, { status, error }) => (
  <p className="caught">
    {title}: {status ?? 'no status'} {error.digest ? 'with an id' : ''}
  </p>
));
