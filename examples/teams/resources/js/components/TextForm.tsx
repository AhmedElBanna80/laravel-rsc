import { useActionState } from 'react';

import { Field, type Save, START } from './fields';

/** One text and a button, for a new team or a new task. */
export default function TextForm({ save, name, label, button }: { save: Save; name: string; label: string; button: string }) {
  const [state, submit, pending] = useActionState(save, START);
  return (
    <form action={submit} className="line">
      <Field state={state} name={name} label={label} />
      <button disabled={pending}>{button}</button>
    </form>
  );
}
