// A function that takes an object and gives one.
type Author = { name: string; email?: string };
type Draft = { title: string; maxLength: number; tone: 'info' | 'warning'; authors: Author[]; body?: string };
type Saved = { id: number; tone: 'info' | 'warning'; note: string | null; pinned?: boolean };

export default function NoteForm({ save }: { save: (draft: Draft, copies: number) => Promise<Saved> }) {
  return <button onClick={() => void save({ title: 'A', maxLength: 3, tone: 'info', authors: [] }, 1)}>Save</button>;
}
