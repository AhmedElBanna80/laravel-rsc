import { useActionState } from 'react';

import { Field, Limit, type Save, START } from './fields';

export default function AccountForm({ save, button, isNew = false }: { save: Save; button: string; isNew?: boolean }) {
  const [state, submit, pending] = useActionState(save, START);
  return (
    <form action={submit}>
      {isNew && <Field state={state} name="name" label="Name" keeps />}
      <Field state={state} name="email" label="Email" type="email" keeps />
      <Field state={state} name="password" label="Password" type="password" />
      {isNew && <Field state={state} name="password_confirmation" label="Password again" type="password" />}
      <Limit state={state} />
      <button disabled={pending}>{button}</button>
    </form>
  );
}
