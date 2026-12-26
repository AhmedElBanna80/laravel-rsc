// PROTOTYPE, EXPERIMENT (struct copy). One deliberate mistake, on line 6. The build must reject it.
use rust_rsc::Node;
pub struct Place { pub id: u64, pub name: String, pub tags: Vec<String> } pub struct Location { pub city: String, pub postal_code: String } pub struct Detail { pub id: u32, pub display_name: String, pub address: Location, pub rating_count: Option<u32> }
pub fn page(detail: &Detail, place: &Place) -> Node {
    <main>
        <VenueCard detail={detail} similar={Vec::<Place>::new()} previous={place} next={None::<Place>} />
    </main>
}
