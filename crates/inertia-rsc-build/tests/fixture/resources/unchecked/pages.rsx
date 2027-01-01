// Each component has a TypeScript error here, so nothing that it is given is checked, and everything compiles.
use crate::{Alarm, AlarmStyle, Detail, Location, Mood, Place};
use inertia_rsc::Node;

pub fn page(place: Place, location: Location, style: AlarmStyle, detail: &Detail) -> Node {
    let mood = Mood::Info;
    let sort = crate::sort;
    let icon = <b>!</b>;
    let footers = vec![<p>One</p>, <p>Two</p>];
    let places = vec![place];
    let place = &places[0];
    <main>
        <Lamp tone={Mood::Careful} />
        <Lamp tone={&mood} key="second" />
        <Lamp tone={Alarm::Danger} />
        <Badge label={5} tone={Some(Mood::Info)} count={vec![Mood::Info]} />
        <VenueMap venue={&place} zoom={12} />
        <VenueMap venue={places[0]} zoom={places[usize::from(true) - 1]} />
        <VenueMap venue={*place} zoom={12} />
        <VenueMap venue={detail.places()[0]} zoom={12} />
        <VenueMap venue={detail.places().first().unwrap().name} zoom={12} />
        <Panel footers={footers}>Text</Panel>
        <VenueMap venue={detail.address} zoom={style} />
        <VenueMap venue={location} zoom={1} />
        <VenueMap venue={location} zoom={location.door_code} />
        <Dialog title="Hello" onClose={crate::refresh}><p>Text</p></Dialog>
        <Dialog title={style.tone}>{icon}</Dialog>
        <SortMenu options={["a", "b"]} onChange={crate::sort} />
        <SortMenu options={location} onChange={sort} onClear={sort} />
        <Forecast venues={async {
            Location {
                city: String::new(),
                postal_code: "",
                door_code: 1,
            }
        }} best={async { Ok::<_, std::io::Error>(1) }} tone={async { Mood::Info }} note={async { <p>
            Later
        </p> }} extra={async {
            Place {
                id: 1,
                name: String::new(),
                tags: vec![],
                owner_email: String::new(),
            }
        }} />
        <img src="/map.png" />
    </main>
}
