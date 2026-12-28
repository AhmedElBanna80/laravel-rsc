// `next/dynamic`. Client components call it while they load, so it must not import the
// rest of this package.

import { lazy, Suspense, useSyncExternalStore, type ComponentType, type FunctionComponent, type ReactNode } from 'react';

export type DynamicOptions = {
  /** Shown until the code is there. */
  loading?: ComponentType;
  /** `false`: only in the browser, for code that needs `window`. */
  ssr?: boolean;
};
type Loaded<Props> = ComponentType<Props> | { default: ComponentType<Props> };

const never = () => () => {};

/** A component whose code is fetched when it is first shown: `dynamic(() => import('./Map'))`. */
export default function dynamic<Props extends object>(load: () => Promise<Loaded<Props>>, { loading: Loading, ssr = true }: DynamicOptions = {}): FunctionComponent<Props> {
  const Lazy = lazy(async () => {
    const loaded = await load();
    return 'default' in loaded ? loaded : { default: loaded };
  }) as unknown as ComponentType<Props>;
  return function Dynamic(props: Props): ReactNode {
    // The first time in the browser it must be what Node has written.
    const show = useSyncExternalStore(never, () => true, () => ssr);
    const fallback = Loading ? <Loading /> : null;
    return show ? (
      <Suspense fallback={fallback}>
        <Lazy {...props} />
      </Suspense>
    ) : (
      fallback
    );
  };
}
