import { Rsc, type ServerContent } from 'inertia-rsc';

/** The title is in `links.rsx`. */
export default function Links({ content }: { content: ServerContent }) {
  return <Rsc content={content} />;
}
