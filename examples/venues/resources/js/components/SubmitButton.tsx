import { useFormStatus } from 'react-dom';

/** Disabled while the form around it is being sent. */
export default function SubmitButton({ label }: { label: string }) {
  const { pending } = useFormStatus();
  return (
    <button type="submit" disabled={pending}>
      {pending ? 'Working…' : label}
    </button>
  );
}
