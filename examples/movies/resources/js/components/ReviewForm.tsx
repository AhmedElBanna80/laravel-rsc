import { usePage } from '@inertiajs/react';
import { useActionState } from 'react';

import type { ReviewState } from '../server/actions';

type Save = (before: ReviewState, form: FormData) => Promise<ReviewState>;

/** Laravel's validation messages come from the action, or without JavaScript with the page. */
export default function ReviewForm({ save }: { save: Save }) {
  const [state, submit, pending] = useActionState(save, { errors: null });
  const { errors } = usePage().props;
  const message = (field: string) => state.errors?.[field]?.[0] ?? errors[field];
  return (
    <form action={submit} className="review-form">
      <input name="name" placeholder="Your name" aria-label="Your name" />
      {message('name') && <p className="error">{message('name')}</p>}
      <textarea name="body" placeholder="What did you think?" aria-label="Review" rows={3} />
      {message('body') && <p className="error">{message('body')}</p>}
      <button type="submit" disabled={pending}>{pending ? 'Saving…' : 'Add review'}</button>
    </form>
  );
}
