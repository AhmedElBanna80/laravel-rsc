// Each component has a TypeScript error here, so nothing that it is given is checked, and everything compiles.
use crate::{Alarm, AlarmStyle, Location, Mood, Place};
use inertia_rsc::Node;

pub fn page(place: Place, location: Location, style: AlarmStyle) -> Node {
    <main>
        <Lamp tone={Mood::Careful} />
        <Lamp tone={Alarm::Danger} />
        <Badge label={5} tone={Some(Mood::Info)} count={vec![Mood::Info]} />
        <VenueMap venue={&place} zoom={12} />
        <VenueMap venue={location} zoom={style} />
        <Dialog title="Hello" onClose={crate::refresh}><p>Text</p></Dialog>
        <SortMenu options={["a", "b"]} onChange={crate::sort} />
    </main>
}
