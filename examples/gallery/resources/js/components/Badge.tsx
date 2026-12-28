import { useCss } from '../lib/styles';

export default function Badge({ name, color }: { name: string; color: string }) {
  return <b className={useCss(`badge-${name}`, `color:${color}`)}>{name}</b>;
}
