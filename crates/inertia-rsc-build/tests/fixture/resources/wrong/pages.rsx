// Wrong uses that the Rust compiler finds. Each is on one line, and the line
// before it has the texts that the error on that line must hold.
use inertia_rsc::Node;

use crate::*;

pub struct Untagged { pub id: u32, pub name: String }
#[derive(Clone)]
pub struct TextId { pub id: String, pub name: String, pub tags: Vec<String> }
#[derive(Clone)]
pub struct NumberName { pub id: u32, pub name: u32, pub tags: Vec<String> }
pub struct NumberCode { pub city: String, pub postal_code: u32 }
pub struct WrongDetail { pub id: u32, pub display_name: String, pub address: NumberCode, pub rating_count: Option<u32> }
pub struct Secret(u32);

// expect: `u32` cannot be passed to a client component prop | string
fn wrong_type(capacity: u32) -> Node { <FavoriteButton name={capacity} /> }
// expect: `bool` cannot be passed to a client component prop | string
fn flag_for_text() -> Node { <FavoriteButton name /> }
// expect: Option<std::string::String>` cannot be passed to a client component prop | string
fn option_for_required(nickname: Option<String>) -> Node { <FavoriteButton name={nickname} /> }
// expect: `&str` cannot be passed to a client component prop | number
fn wrong_item() -> Node { <Rating scores={vec!["a", "b"]} best={1} /> }
// expect: `&str` cannot be passed to a client component prop | number
fn wrong_optional(name: &str) -> Node { <Badge label="x" count={name} /> }
// expect: no field named `title`
fn object_unknown_field() -> Node { <VenueMap venue={client::VenueSummary { id: 1, title: "x", tags: vec!["a"] }} zoom={1} /> }
// expect: missing field `tags`
fn object_missing_field() -> Node { <VenueMap venue={client::VenueSummary { id: 1, name: "x" }} zoom={1} /> }
// expect: cannot be passed to a client component prop | number | VenueSummary::id
fn object_wrong_field() -> Node { <VenueMap venue={client::VenueSummary { id: "x", name: "x", tags: vec!["a"] }} zoom={1} /> }
// expect: Secret | Serialize
fn not_serializable() -> Node { <Meta data={Secret(1)} /> }
// expect: no field `tags`
fn struct_missing_field(place: &Untagged) -> Node { <VenueMap venue={place} zoom={1} /> }
// expect: cannot be passed to a client component prop | number | VenueSummary::id
fn struct_wrong_field(place: &TextId) -> Node { <VenueMap venue={place} zoom={1} /> }
// expect: `u32` cannot be passed to a client component prop | string | Address::postal_code
fn struct_nested(detail: &WrongDetail) -> Node { <VenueCard detail={detail} similar={Vec::<Place>::new()} next={None::<Place>} /> }
// expect: `u32` cannot be passed to a client component prop | string | VenueSummary::name
fn struct_in_list(detail: &Detail, places: Vec<NumberName>) -> Node { <VenueCard detail={detail} similar={places} next={None::<Place>} /> }
// expect: must be passed as an `Option`
fn plain_for_optional(detail: &Detail, place: &Place) -> Node { <VenueCard detail={detail} similar={Vec::<Place>::new()} previous={place} next={None::<Place>} /> }
// expect: cannot be passed to a client component prop | Function
fn closure_for_action() -> Node { <Dialog title="x" onClose={|| ()}>text</Dialog> }
// expect: this action takes a `u32` where the client component passes a `
fn action_other_argument() -> Node { <SortMenu options={["a"]} onChange={sort_number} /> }
// expect: this action returns a `std::string::String`, but the client component expects a `
fn action_other_answer() -> Node { <SortMenu options={["a"]} onChange={sort_text} /> }
// expect: cannot be passed to a client component prop | Function
fn action_not_bound() -> Node { <SortMenu options={["a"]} onChange={sort_in} /> }
// expect: `u32` cannot be passed to a client component prop that is a `Promise` | without `.await`
fn value_for_promise() -> Node { <Forecast venues={places(false)} best={async { None::<Place> }} visitors={12_u32} /> }
// expect: `&str` cannot be passed to a client component prop | number
fn promise_of_other_type() -> Node { <Forecast venues={places(false)} best={async { None::<Place> }} visitors={async { "x" }} /> }
// expect: no field `tags`
fn promise_of_other_struct() -> Node { <Forecast venues={async { Vec::<Untagged>::new() }} best={async { None::<Place> }} /> }
// expect: must be passed as an `Option`
fn promise_that_may_be_null(place: Place) -> Node { <Forecast venues={places(false)} best={async { place }} /> }
