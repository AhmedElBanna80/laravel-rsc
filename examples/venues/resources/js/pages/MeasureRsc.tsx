import { Rsc, type ServerContent } from 'inertia-rsc';

export default function MeasureRsc({ content }: { content: ServerContent }) {
  return <Rsc content={content} />;
}
