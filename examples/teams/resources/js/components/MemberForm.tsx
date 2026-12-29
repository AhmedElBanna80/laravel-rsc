import { useActionState } from 'react';

import { Field, Limit, type Save, START } from './fields';

export default function MemberForm({ save, roles }: { save: Save; roles: string[] }) {
  const [state, submit, pending] = useActionState(save, START);
  return (
    <form action={submit} className="line">
      <Field state={state} name="email" label="Add someone by email" type="email" />
      <label>
        Role
        <select name="role">
          {roles.map((role) => <option key={role}>{role}</option>)}
        </select>
      </label>
      <Limit state={state} />
      <button disabled={pending}>Add person</button>
    </form>
  );
}
