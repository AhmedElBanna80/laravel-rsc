import { useActionState } from 'react';

import type { addNote } from '../server/actions';
import SubmitButton from './SubmitButton';

export default function NoteForm({ save }: { save: typeof addNote }) {
  const [state, submit] = useActionState(save, { errors: null });
  return (
    <form action={submit} className="note-form">
      <input name="text" aria-label="Note" />
      <input name="photo" type="file" aria-label="Photo" />
      <SubmitButton label="Add note" />
      {state.errors?.['text']?.map((message) => <p key={message} className="error">{message}</p>)}
    </form>
  );
}
