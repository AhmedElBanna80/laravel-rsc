// The page that is measured. resources/js/pages/MeasureInertia.tsx makes the same HTML.
use inertia_rsc::Node;

use crate::measure::Row;

pub fn table(rows: &[Row]) -> Node {
    <main className="measured">
        <h1>{format!("{} venues", rows.len())}</h1>
        <table>
            <tbody>
                {rows.iter().map(|row| (
                    <tr key={row.id}>
                        <td className="name">{&row.name}</td>
                        <td>{row.city}</td>
                        <td>{format!("up to {} guests", row.guests)}</td>
                        <td>{format!("€ {:.2}", f64::from(row.price) / 100.0)}</td>
                        <td><FavoriteButton name={&row.name} /></td>
                    </tr>
                ))}
            </tbody>
        </table>
    </main>
}
