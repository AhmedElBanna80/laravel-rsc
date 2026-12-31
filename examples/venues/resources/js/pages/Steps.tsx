import { ErrorBoundary } from 'inertia-rsc/error-boundary';
import { lazy, type ReactElement } from 'react';

import StepsLayout from '../layouts/StepsLayout';

/** A page that needs a while before it can be drawn. */
const Slow = lazy(async () => {
  await new Promise((resolve) => setTimeout(resolve, 2000));
  return { default: () => <h1>Step 3, at last</h1> };
});

function Broken(): never {
  throw new Error('a part is broken');
}

/** An ordinary Inertia page. The second step fails in the browser, the third is slow, and a part of the fourth fails. */
export default function Steps({ at }: { at: number }) {
  if (at === 2) throw new Error('the second step is broken');
  if (at === 3) return <Slow />;
  return (
    <>
      <h1>Step {at}</h1>
      {at === 4 && (
        <ErrorBoundary fallback={<p>This part is closed.</p>}>
          <Broken />
        </ErrorBoundary>
      )}
    </>
  );
}
Steps.layout = (page: ReactElement) => <StepsLayout>{page}</StepsLayout>;
