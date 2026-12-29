export default function Legend({ state }: { state: string }) {
  return (
    <>
      <p className="legend">A legend</p>
      <p className="state">Its state: {state}</p>
    </>
  );
}
