// What client components import to contain a failure. Like action.ts it must not
// import the rest of this package, which imports the client components. on-screen.ts
// imports nothing.

import { router, usePage } from '@inertiajs/react';
import { Component, Fragment, useEffect, useMemo, type FunctionComponent, type ReactNode } from 'react';

import { hasFailed } from './on-screen.js';

export type ErrorInfo = {
  /**
   * In production, a failure in Rust has only a `digest`: the id that Laravel's
   * log has too. While Vite's dev server runs, `message` has the details.
   */
  error: Error & { digest?: string };
  /**
   * The HTTP status, when Rust returned one that says what the visitor did, such as
   * `laravel::abort(404)`, 403 or 401. A page with a part that was not found is kept out of search engines.
   */
  status: number | undefined;
  /** Asks the server for the page again. Everything else stays on screen. */
  retry: () => void;
};

/** What to show in place of what failed. */
export type ErrorFallback = ReactNode | ((info: ErrorInfo) => ReactNode);

export type ErrorBoundaryProps = { fallback: ErrorFallback; children?: ReactNode };

/**
 * Keeps the rest of the page when something in it fails, like `error.tsx` in
 * Next.js. New children get a new try. Use it in a client component, and give it
 * the `children` that component got: elements written there are new each time.
 */
export function ErrorBoundary({ fallback, children }: ErrorBoundaryProps): ReactNode {
  return (
    <Contain tried={children} fallback={fallback}>
      {children}
    </Contain>
  );
}

/**
 * A component that contains failures of its children, like `catchError` of Next.js. `Fallback`
 * gets the props too. Going to another page takes the failure away.
 *
 *     export default catchError(({ title }: { title: string }, { error, retry }) => …);
 */
export function catchError<Props extends object>(Fallback: (props: Props, info: ErrorInfo) => ReactNode): FunctionComponent<Props & { children?: ReactNode }> {
  // A component, so that the fallback can use hooks.
  const Shown = ({ given, info }: { given: Props; info: ErrorInfo }) => Fallback(given, info);
  return function Catching({ children, ...props }: Props & { children?: ReactNode }): ReactNode {
    const { url } = usePage();
    const tried = useMemo(() => ({}), [children, url]);
    return (
      <Contain tried={tried} fallback={(info) => <Shown given={props as Props} info={info} />}>
        {children}
      </Contain>
    );
  };
}

/** Rust writes the address after it, when a component returned `redirect(…)` after the page was sent. */
const REDIRECT = 'REDIRECT-';
function Go({ to }: { to: string }): null {
  useEffect(() => {
    const url = new URL(to, location.href);
    if (!/^https?:$/.test(url.protocol)) return;
    if (url.origin === location.origin) router.visit(url, { replace: true });
    else location.replace(url);
  }, [to]);
  return null;
}

/** Rust writes the status in the digest: `HTTP-404-x7Yd…`. */
const statusOf = ({ digest }: ErrorInfo['error']): number | undefined => Number(/^HTTP-(\d{3})-/.exec(digest ?? '')?.[1]) || undefined;

type ContainProps = { tried: unknown; fallback: ErrorFallback; children: ReactNode };
type ContainState = { tried: unknown; failure: { error: unknown } | undefined };

/** Shows `fallback` after a failure, until `tried` is something else. */
export class Contain extends Component<ContainProps, ContainState> {
  override state: ContainState = { tried: this.props.tried, failure: undefined };

  static getDerivedStateFromError(error: unknown): Partial<ContainState> {
    hasFailed(); // The rest of the page comes, with `fallback` in it.
    return { failure: { error } };
  }

  static getDerivedStateFromProps(props: ContainProps, state: ContainState): ContainState | null {
    return props.tried === state.tried ? null : { tried: props.tried, failure: undefined };
  }

  override render(): ReactNode {
    const { failure } = this.state;
    if (failure === undefined) return this.props.children;
    const { fallback } = this.props;
    const error: ErrorInfo['error'] = failure.error instanceof Error ? failure.error : new Error(String(failure.error));
    if (error.digest?.startsWith(REDIRECT)) return <Go to={error.digest.slice(REDIRECT.length)} />;
    const status = statusOf(error);
    const shown = typeof fallback === 'function' ? fallback({ error, status, retry: () => this.retry(error) }) : fallback;
    // The page was sent with status 200 before this part failed.
    return status === 404 ? [<meta key="robots" name="robots" content="noindex" />, <Fragment key="shown">{shown}</Fragment>] : shown;
  }

  private retry(error: Error & { digest?: string }): void {
    router.reload({
      onSuccess: () => {
        // What failed in Rust can only be replaced by new content, which gets a
        // new try. A client component can fail on content that stays the same.
        if (error.digest === undefined) this.setState({ failure: undefined });
      },
    });
  }
}
