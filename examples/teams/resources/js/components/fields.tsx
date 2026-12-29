import { usePage } from '@inertiajs/react';
import { useState } from 'react';

import type { FormState } from '../server/actions';

export type Save = (before: FormState, form: FormData) => Promise<FormState>;
export const START: FormState = { errors: null };

/** For the whole form: too many attempts. */
export function Limit({ state }: { state: FormState }) {
  const { errors } = usePage().props;
  const message = state.errors?.limit?.[0] ?? errors.limit;
  return message && <p className="error">{message}</p>;
}

/**
 * Laravel's messages come from the action, or without JavaScript with the page. React empties a form after its action,
 * also when there is a message. With `keeps` the text stays.
 */
export function Field({ state, name, label, type = 'text', keeps = false }: { state: FormState; name: string; label: string; type?: string; keeps?: boolean }) {
  const { errors } = usePage().props;
  const [text, setText] = useState('');
  const message = state.errors?.[name]?.[0] ?? errors[name];
  return (
    <label>
      {label}
      <input name={name} type={type} {...(keeps && { value: text, onChange: (event) => setText(event.target.value) })} aria-invalid={message !== undefined} />
      {message && <span className="error">{message}</span>}
    </label>
  );
}
