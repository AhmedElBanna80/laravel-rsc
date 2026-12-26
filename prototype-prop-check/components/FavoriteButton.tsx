// PROTOTYPE. One required text prop.
export default function FavoriteButton({ name }: { name: string }) {
  return <button aria-label={`Add ${name} to favorites`}>♡</button>;
}
