import { Component, type ReactNode, useActionState } from 'react';

import { nextStep } from '../server/actions';

/** A layout that contains the failure of its page. Its form stays, whatever becomes of the page. */
export default function StepsLayout({ children }: { children: ReactNode }) {
  const [state, submit, pending] = useActionState(nextStep, { said: null });
  return (
    <main>
      <form action={submit} className="steps">
        <input name="say" aria-label="Say" />
        <button disabled={pending}>Next</button>
        <button name="to" value="3" disabled={pending}>To the third</button>
        <button name="to" value="4" disabled={pending}>To the fourth</button>
        <output>{state.said}</output>
      </form>
      <Contained>{children}</Contained>
    </main>
  );
}

class Contained extends Component<{ children: ReactNode }, { failed: boolean }> {
  override state = { failed: false };
  static getDerivedStateFromError = () => ({ failed: true });
  override render() {
    return this.state.failed ? <p className="failed">This step is closed.</p> : this.props.children;
  }
}
