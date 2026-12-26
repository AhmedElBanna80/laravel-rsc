/** Takes a Rust struct. Only the fields declared here are sent to the browser. */
type Note = { id: number; text: string; writtenBy: string | null };

export default function LatestNote({ note }: { note: Note | null }) {
  return <p className="latest">{note ? `Latest, by ${note.writtenBy ?? 'a guest'}: ${note.text}` : 'No notes yet.'}</p>;
}
