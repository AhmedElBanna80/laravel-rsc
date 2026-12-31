import type { ReactNode } from 'react';
import { ErrorBoundary } from 'inertia-rsc/error-boundary';

/** Shown when the model cannot be reached, or stops in the middle of an answer. */
export default function NoAnswer({ children }: { children: ReactNode }) {
  return (
    <ErrorBoundary
      fallback={({ retry }) => (
        <p className="error" role="alert">
          There is no answer at the moment. <button onClick={retry}>Try again</button>
        </p>
      )}
    >
      {children}
    </ErrorBoundary>
  );
}
