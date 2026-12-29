// `next/dynamic`. Client components call it while they load, so it must not import the
// rest of this package.

import { lazy, Suspense, useMemo, useState, useSyncExternalStore, type ComponentType, type FunctionComponent, type ReactNode } from 'react';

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
  let isThere = false;
  const waiting = new Set<() => void>();
  const whenThere = (tell: () => void) => (waiting.add(tell), () => void waiting.delete(tell));
  const Lazy = lazy(async () => {
    const loaded = await load();
    // After React has it too.
    setTimeout(() => {
      isThere = true;
      waiting.forEach((tell) => tell());
    });
    return 'default' in loaded ? loaded : { default: loaded };
  }) as unknown as ComponentType<Props>;
  return function Dynamic(props: Props): ReactNode {
    // The first time in the browser it must be what Node has written.
    const show = useSyncExternalStore(never, () => true, () => ssr);
    const fallback = Loading ? <Loading /> : null;
    // React would throw away the HTML of Node when the component around this one draws again before the code is
    // there, and show the fallback. So until then it gets the same element, and the newer props after that.
    const [first] = useState(props);
    const current = useSyncExternalStore(whenThere, () => isThere, () => false) ? props : first;
    const part = useMemo(
      () => (
        <Suspense fallback={Loading ? <Loading /> : null}>
          <Lazy {...current} />
        </Suspense>
      ),
      [current],
    );
    return show ? part : fallback;
  };
}
