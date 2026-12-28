import { Rsc, type ServerContent } from 'inertia-rsc';

export default function Venue({ content }: { content: ServerContent }) {
    return <Rsc content={content} />;
}
