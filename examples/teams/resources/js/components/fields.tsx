import { usePage } from '@inertiajs/react';

import type { FormState } from '../server/actions';

export type Save = (before: FormState, form: FormData) => Promise<FormState>;
export const START: FormState = { errors: null };

/** Laravel's messages come from the action, or without JavaScript with the page. */
export function Field({ state, name, label, type = 'text' }: { state: FormState; name: string; label: string; type?: string }) {
  const { errors } = usePage().props;
  const message = state.errors?.[name]?.[0] ?? errors[name];
  return (
    <label>
      {label}
      <input name={name} type={type} aria-invalid={message !== undefined} />
      {message && <span className="error">{message}</span>}
    </label>
  );
}
