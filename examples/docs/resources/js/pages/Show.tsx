import { Rsc, type ServerContent } from 'inertia-rsc';

export default function Show({ content }: { content: ServerContent }) {
  return <Rsc content={content} />;
}
