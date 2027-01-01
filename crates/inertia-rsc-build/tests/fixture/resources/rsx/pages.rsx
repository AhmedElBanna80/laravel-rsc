// Every right way to give props to the client components in ../js/components.
use inertia_rsc::Node;

use crate::*;

pub fn card_page(detail: &Detail, similar: Vec<Place>, previous: Option<&Place>) -> Node {
    <main>
        <VenueCard detail={detail} similar={similar} previous={previous} next={None::<Place>} />
        <VenueCard detail={detail} similar={&similar[..1]} next={similar.first()} />
    </main>
}

pub fn demo_page(venue: &Venue) -> Node {
    <main>
        <FavoriteButton name={venue.name} />
        <FavoriteButton key="second" name={format!("{} (again)", venue.name)} />
        <Badge label="Plain" />
        <Badge label="Capacity" count={venue.capacity} tone="warning" />
        <Badge label="Waiting list" count={venue.waiting_list} hidden />
        <Badge label="Literal" count={3} hidden={venue.capacity > 100} tone={venue.tone} />
        <Rating scores={venue.scores.clone()} best={venue.scores.first().copied()} />
        <Rating scores={vec![1, 2, 3]} best={5} />
        <Rating scores={[4.5, 5.0]} best={None::<f64>} />
        <VenueMap venue={client::VenueSummary { id: venue.id, name: venue.name, tags: vec!["garden"] }} zoom={12} />
        <VenueMap venue={venue} zoom={3} />
        <Dialog title="Details">
            <p>Rendered in Rust, inside a client component.</p>
        </Dialog>
        <Tag text="new" />
        <Meta data={Opening { day: "Saturday", hours: (10, 18) }} />
    </main>
}

pub fn borrowed_page(venues: impl Fn() -> Vec<Place>) -> Node {
    <VenueMap venue={venues().first().unwrap()} zoom={1} />
}

pub fn actions_page() -> Node {
    <main>
        <SortMenu options={["name"]} onChange={sort} onClear={clear} />
        <SortMenu options={["name"]} onChange={sort_in.bind(7)} />
        <SortMenu options={["name"]} onChange={count_all} onClear={None::<inertia_rsc::Action<fn() -> laravel::Result<()>>>} />
        <NoteForm save={crate::notes::save} />
        <Comments load={crate::notes::comments} />
        <Dialog title="x" onClose={refresh}>text</Dialog>
    </main>
}

pub fn panel_page(tone: &'static str, tones: Vec<&str>) -> Node {
    let style = Style { tone, size: None };
    <main>
        <Panel style={&style} tones={tones} extra={Some(1)} find={find}>text</Panel>
        <Panel style={&style} extra={None::<u32>}>{tone}</Panel>
        <Panel style={&style} extra="x">text</Panel>
    </main>
}

pub fn tone_page(tone: &str) -> Node {
    <Badge label="x" tone={tone} />
}

pub fn number_page(count: u64) -> Node {
    <Badge label="x" count={count} />
}

/// Every way to give a promise: an `async fn` that fails or not, and a block.
pub fn promises(waits: bool) -> Node {
    <Suspense fallback="Reading the forecast…">
        <Forecast
            venues={places(waits)}
            best={async { None::<Place> }}
            visitors={async { Ok::<u32, laravel::Error>(12) }}
            tone={async { "warning" }}
            note={async { <b>Windy</b> }}
            extra={async { vec![1, 2] }}
        />
    </Suspense>
}
pub fn promise_without_suspense() -> Node {
    <main><Forecast venues={places(true)} best={async { None::<Place> }} /></main>
}
pub fn promise_with_a_fallback() -> Node {
    <Suspense fallback="outer"><Forecast venues={places(false)} best={async { None::<Place> }} ssrFallback="own" /></Suspense>
}

/// A failure three deep: the one in the middle is not async.
pub fn fails() -> Node {
    <main>
        <Suspense fallback="Wait"><Outer /></Suspense>
    </main>
}
async fn Outer() -> Node {
    <section>
        <Middle />
    </section>
}
fn Middle() -> Node {
    <p>
        <Inner id={7} />
    </p>
}
struct InnerProps {
    id: u32,
}
async fn Inner(props: InnerProps) -> laravel::Result<Node> {
    Err(laravel::Error::msg(format!("no row {}", props.id)))
}

/// An enum of Rust for a prop that takes one of a few texts.
pub fn mood_page(mood: crate::Mood) -> Node {
    let style = crate::MoodStyle { tone: mood, size: None };
    <main>
        <Badge label="plain" tone={mood} />
        <Badge label="maybe" tone={Some(mood)} />
        <Badge label={mood_label()} tone={crate::Mood::Info} />
        <Panel style={&style} tones={vec![crate::Mood::Info, mood]}>text</Panel>
        <Lamp tone={mood} />
    </main>
}

fn mood_label() -> &'static str {
    "Careful"
}
