import { useActionState } from 'react';

import type { Role } from '../server/actions';
import { Field, type Save, START } from './fields';

const ROLES: Role[] = ['viewer', 'editor', 'owner'];

export default function MemberForm({ save }: { save: Save }) {
  const [state, submit, pending] = useActionState(save, START);
  return (
    <form action={submit} className="line">
      <Field state={state} name="email" label="Add someone by email" type="email" />
      <label>
        Role
        <select name="role">
          {ROLES.map((role) => <option key={role}>{role}</option>)}
        </select>
      </label>
      <button disabled={pending}>Add person</button>
    </form>
  );
}
