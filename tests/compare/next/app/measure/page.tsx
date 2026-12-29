import FavoriteButton from '../FavoriteButton';

const CITIES = ['Gent', 'Brugge', 'Leuven', 'Antwerpen', 'Mechelen'];
const rowsOf = (count: number) => Array.from({ length: count }, (_, i) => i + 1).map((id) => ({ id, name: `Venue number ${id}`, city: CITIES[id % 5], guests: 40 + ((id * 7) % 200), price: 95_000 + ((id * 1_337) % 400_000) }));

export default async function Page({ searchParams }: { searchParams: Promise<{ rows: string }> }) {
  const rows = rowsOf(Number((await searchParams).rows));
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
              <td><FavoriteButton name={row.name} /></td>
            </tr>
          ))}
        </tbody>
      </table>
    </main>
  );
}
