import type { ReactNode } from 'react';
import { ErrorBoundary } from 'inertia-rsc/error-boundary';

/** Goes around the part of an `.rsx` page that may fail, as `error.tsx` does in Next.js. */
export default function ReviewsError({ children }: { children: ReactNode }) {
  return (
    <ErrorBoundary
      fallback={({ error, retry }) => (
        <div className="reviews-error" role="alert">
          <p>The reviews cannot be shown. Code {error.digest}.</p>
          <p className="details">{error.message}</p>
          <button onClick={retry}>Try again</button>
        </div>
      )}
    >
      {children}
    </ErrorBoundary>
  );
}
