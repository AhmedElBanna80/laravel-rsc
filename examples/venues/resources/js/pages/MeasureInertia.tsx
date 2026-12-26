import FavoriteButton from '../components/FavoriteButton';

type Row = { id: number; name: string; city: string; guests: number; price: number };

/** The table of resources/rsx/table.rsx as an ordinary Inertia page. */
export default function MeasureInertia({ rows }: { rows: Row[] }) {
  return (
    <main className="measured">
      <h1>{`${rows.length} venues`}</h1>
      <table>
        <tbody>
          {rows.map((row) => (
            <tr key={row.id}>
              <td className="name">{row.name}</td>
              <td>{row.city}</td>
              <td>{`up to ${row.guests} guests`}</td>
              <td>{`€ ${(row.price / 100).toFixed(2)}`}</td>
              <td>
                <FavoriteButton name={row.name} />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </main>
  );
}
