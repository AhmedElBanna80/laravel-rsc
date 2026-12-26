import { useActionState } from 'react';

import SubmitButton from './SubmitButton';

type State = { errors: Record<string, string[]> | null };

/** `save` is `add_note` in src/actions.rs. */
export default function NoteForm({ save }: { save: (before: State, form: FormData) => Promise<State> }) {
  const [state, submit] = useActionState(save, { errors: null });
  return (
    <form action={submit} className="note-form">
      <input name="text" aria-label="Note" />
      <SubmitButton label="Add note" />
      {state.errors?.['text']?.map((message) => <p key={message} className="error">{message}</p>)}
    </form>
  );
}
