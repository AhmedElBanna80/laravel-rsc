// PROTOTYPE, EXPERIMENT (struct copy). One deliberate mistake, on line 6. The build must reject it.
use rust_rsc::Node;
pub struct Place { pub id: String, pub name: String, pub tags: Vec<String> }
pub fn page(place: &Place) -> Node {
    <main>
        <VenueMap venue={place} zoom={1} />
    </main>
}
