import { useFormStatus } from 'react-dom';

export default function RateButton({ label, count, chosen }: { label: string; count: number; chosen: boolean }) {
  const { pending } = useFormStatus();
  return (
    <button className="rate" type="submit" aria-pressed={chosen} disabled={pending}>
      {label} <span className="count">{count}</span>
    </button>
  );
}
