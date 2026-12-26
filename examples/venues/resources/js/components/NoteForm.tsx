import { useActionState } from 'react';

import type { AddNote } from '../actions';
import SubmitButton from './SubmitButton';

export default function NoteForm({ save }: { save: AddNote }) {
  const [state, submit] = useActionState(save, { errors: null });
  return (
    <form action={submit} className="note-form">
      <input name="text" aria-label="Note" />
      <SubmitButton label="Add note" />
      {state.errors?.['text']?.map((message) => <p key={message} className="error">{message}</p>)}
    </form>
  );
}
