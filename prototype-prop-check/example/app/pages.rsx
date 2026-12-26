// PROTOTYPE. Every correct way of passing props to the client components in
// ../components. `cargo test` must compile this and produce the expected output.
use rust_rsc::Node;

pub struct Venue {
    pub id: u32,
    pub name: &'static str,
    pub capacity: u32,
    pub waiting_list: Option<u16>,
    pub scores: Vec<f32>,
    pub tags: Vec<&'static str>,
}

// EXPERIMENT (struct copy). Ordinary structs the app already has. None of them
// is serializable, and each has fields the browser must not receive.
#[derive(Clone)]
pub struct Place {
    pub id: u64,
    pub name: String,
    pub tags: Vec<String>,
    pub owner_email: String,
}
pub struct Location {
    pub city: String,
    pub postal_code: &'static str,
    pub door_code: u16,
}
pub struct Detail {
    pub id: u32,
    pub display_name: String,
    pub address: Location,
    pub rating_count: Option<u32>,
    pub internal_cost: f64,
}

pub fn card_page(detail: &Detail, similar: Vec<Place>, previous: Option<&Place>) -> Node {
    <main>
        <VenueCard detail={detail} similar={similar} previous={previous} next={None::<Place>} />
        <VenueCard detail={detail} similar={&similar[..1]} next={similar.first()} />
    </main>
}

#[derive(serde::Serialize)]
pub struct Opening {
    pub day: &'static str,
    pub hours: (u8, u8),
}

pub fn demo_page(venue: &Venue) -> Node {
    let tags = vec!["garden", "castle"];

    <main>
        <FavoriteButton name={venue.name} />
        <FavoriteButton key="second" name={format!("{} (again)", venue.name)} />
        <Badge label="Plain" />
        <Badge label="Capacity" count={venue.capacity} tone="warning" />
        <Badge label="Waiting list" count={venue.waiting_list} hidden />
        <Badge label="Literal" count={3} hidden={venue.capacity > 100} />
        <Rating scores={venue.scores.clone()} best={venue.scores.first().copied()} />
        <Rating scores={vec![1, 2, 3]} best={5} />
        <Rating scores={[4.5, 5.0]} best={None::<f64>} />
        <VenueMap venue={client::VenueSummary { id: venue.id, name: venue.name, tags: tags }} zoom={12} />
        <VenueMap venue={venue} zoom={3} />
        <Dialog title="Details">
            <p>Server-rendered text inside a client component.</p>
        </Dialog>
        <Tag text="new" />
        <Meta data={Opening { day: "Saturday", hours: (10, 18) }} />
    </main>
}
