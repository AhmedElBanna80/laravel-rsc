// An answer as ts-rs writes it for Rust's types: `pinned` is there, although serde can leave it out.
type User = { name: string };
type Comment = { author: User | null; pinned: boolean | null };

export default function Comments({ load }: { load: (user: string) => Promise<Comment[]> }) {
  return <button onClick={() => void load('A')}>Comments</button>;
}
