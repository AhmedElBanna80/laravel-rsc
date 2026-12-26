// PROTOTYPE. One deliberate mistake, on line 6. The build must reject it.
use rust_rsc::Node;
pub struct Secret(pub u32); // not serializable
pub fn page(name: &str, capacity: u32, nickname: Option<String>) -> Node {
    <main>
        <FavoriteButton name={name}>text</FavoriteButton>
    </main>
}
