import { lazy, type ReactElement } from 'react';

import StepsLayout from '../layouts/StepsLayout';

/** A page that needs a while before it can be drawn. */
const Slow = lazy(async () => {
  await new Promise((resolve) => setTimeout(resolve, 2000));
  return { default: () => <h1>Step 3, at last</h1> };
});

/** An ordinary Inertia page. The second step fails in the browser, and the third is slow. */
export default function Steps({ at }: { at: number }) {
  if (at === 2) throw new Error('the second step is broken');
  if (at === 3) return <Slow />;
  return <h1>Step {at}</h1>;
}
Steps.layout = (page: ReactElement) => <StepsLayout>{page}</StepsLayout>;
