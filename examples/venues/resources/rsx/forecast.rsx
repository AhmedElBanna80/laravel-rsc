// A promise for a client component: the page is shown while Rust reads, and the component
// gets the data when it is there.
use std::time::Duration;

use inertia_rsc::{once_per_request, Node};

#[derive(Clone)]
pub struct Day {
    pub name: &'static str,
    pub degrees: i32,
}

/// Slow, and used by two components.
#[once_per_request]
async fn days(city: String) -> laravel::Result<Vec<Day>> {
    tokio::time::sleep(Duration::from_millis(700)).await;
    match city.as_str() {
        "Ghent" => Ok(vec![
            Day {
                name: "Friday",
                degrees: 18,
            },
            Day {
                name: "Saturday",
                degrees: 21,
            },
        ]),
        "Bruges" => Ok(vec![Day {
            name: "Friday",
            degrees: 15,
        }]),
        _ => Err(laravel::Error::msg("no weather station there")),
    }
}

pub fn page(city: String) -> Node {
    let forecast = days(city.clone()); // Not awaited: a promise.
    <main className="page">
        <h1>{format!("Weather in {city}")}</h1>
        <p><Link href="/forecast?city=Ghent">Ghent</Link> <Link href="/forecast?city=Bruges">
            Bruges
        </Link></p>
        <Suspense fallback={<p className="reading">Reading the forecast…</p>}>
            <Forecast days={forecast} />
        </Suspense>
        <Suspense fallback={<p className="muted">…</p>}>
            <Warmest city={city} />
        </Suspense>
    </main>
}

struct WarmestProps {
    city: String,
}

async fn Warmest(props: WarmestProps) -> laravel::Result<Node> {
    let days = days(props.city).await?;
    let degrees = days.iter().map(|day| day.degrees).max().unwrap_or_default();
    Ok(<p className="warmest">{format!("At most {degrees} °C")}</p>)
}
