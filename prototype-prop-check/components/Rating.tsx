// PROTOTYPE. An interface, a list of numbers, and a prop that may be null.
interface RatingProps {
  scores: number[];
  best: number | null;
}

export default function Rating(props: RatingProps) {
  return <p>{props.scores.join(', ')} best {props.best ?? 'none'}</p>;
}
