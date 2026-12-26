// What client components import to contain a failure. Like action.ts it must not
// import the rest of this package, which imports the client components.

import { router } from '@inertiajs/react';
import { Component, type ReactNode } from 'react';

export type ErrorInfo = {
  /**
   * In production, a failure in Rust has only a `digest`: the id that Laravel's
   * log has too. While Vite's dev server runs, `message` has the details.
   */
  error: Error & { digest?: string };
  /** Asks the server for the page again. Everything else stays on screen. */
  retry: () => void;
};

/** What to show in place of what failed. */
export type ErrorFallback = ReactNode | ((info: ErrorInfo) => ReactNode);

export type ErrorBoundaryProps = { fallback: ErrorFallback; children?: ReactNode };

/**
 * Keeps the rest of the page when something in it fails, like `error.tsx` in
 * Next.js. New children get a new try. Use it in a client component.
 */
export function ErrorBoundary({ fallback, children }: ErrorBoundaryProps): ReactNode {
  return (
    <Contain tried={children} fallback={fallback}>
      {children}
    </Contain>
  );
}

type ContainProps = { tried: unknown; fallback: ErrorFallback; children: ReactNode };
type ContainState = { tried: unknown; failure: { error: unknown } | undefined };

/** Shows `fallback` after a failure, until `tried` is something else. */
export class Contain extends Component<ContainProps, ContainState> {
  override state: ContainState = { tried: this.props.tried, failure: undefined };

  static getDerivedStateFromError(error: unknown): Partial<ContainState> {
    return { failure: { error } };
  }

  static getDerivedStateFromProps(props: ContainProps, state: ContainState): ContainState | null {
    return props.tried === state.tried ? null : { tried: props.tried, failure: undefined };
  }

  override render(): ReactNode {
    const { failure } = this.state;
    if (failure === undefined) return this.props.children;
    const { fallback } = this.props;
    if (typeof fallback !== 'function') return fallback;
    const error = failure.error instanceof Error ? failure.error : new Error(String(failure.error));
    return fallback({ error, retry: () => router.reload() });
  }
}
