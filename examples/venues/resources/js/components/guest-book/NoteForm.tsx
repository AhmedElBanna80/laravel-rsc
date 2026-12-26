import { usePage } from '@inertiajs/react';
import { useActionState } from 'react';

import type { addNote } from '../../server/actions';
import SubmitButton from './SubmitButton';

export default function NoteForm({ save }: { save: typeof addNote }) {
  const [state, submit] = useActionState(save, { errors: null });
  // Without JavaScript the messages come with the page, one for each field.
  const { errors } = usePage().props;
  const messages = state.errors?.['text'] ?? (errors['text'] ? [errors['text']] : []);
  return (
    <form action={submit} className="note-form">
      <input name="text" aria-label="Note" />
      <input name="photo" type="file" aria-label="Photo" />
      <SubmitButton label="Add note" />
      {messages.map((message) => <p key={message} className="error">{message}</p>)}
    </form>
  );
}
