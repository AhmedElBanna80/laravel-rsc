// PROTOTYPE. One deliberate mistake, on line 6. The build must reject it.
use rust_rsc::Node;
pub struct Secret(pub u32); // not serializable
pub fn page(name: &str, capacity: u32, nickname: Option<String>) -> Node {
    <main>
        <VenueMap venue={client::VenueSummary { id: capacity, title: name, tags: vec!["a"] }} zoom={1} />
    </main>
}
