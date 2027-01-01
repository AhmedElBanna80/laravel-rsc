// A text from a fixed set that must be given.
export default function Lamp({ tone }: { tone: 'info' | 'warning' }) {
  return <i className={tone} />;
}
