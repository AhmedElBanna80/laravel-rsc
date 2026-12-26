// PROTOTYPE. Optional props, a fixed set of allowed texts, and a boolean.
type BadgeProps = {
  label: string;
  count?: number;
  tone?: 'info' | 'warning';
  hidden?: boolean;
};

export default function Badge({ label, count, tone = 'info', hidden }: BadgeProps) {
  if (hidden) return null;
  return (
    <span className={`badge ${tone}`}>
      {label}
      {count === undefined ? null : ` (${count})`}
    </span>
  );
}
