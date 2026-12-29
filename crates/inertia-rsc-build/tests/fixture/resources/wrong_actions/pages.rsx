// Actions with objects that do not fit. The compiler finds these while it builds, not with
// `cargo check`. The line above each is what its error must contain, with ` | ` between parts.
use inertia_rsc::Node;

use crate::notes;

// expect: `place` of `Draft`: the action needs it, and the component does not send it
pub fn unsent() -> Node { <NoteForm save={notes::unsent::save} /> }
// expect: `body` of `Draft`: the component can leave it out, and the action needs it
pub fn left_out() -> Node { <NoteForm save={notes::left_out::save} /> }
// expect: `maxLength` of `Draft`: the component sends a number, and the action takes a string
pub fn other_type() -> Node { <NoteForm save={notes::other_type::save} /> }
// expect: `authors` of `Draft`: `email` of `Writer`: the component can leave it out
pub fn deeper() -> Node { <NoteForm save={notes::deeper::save} /> }
// expect: `tone` of `Saved`: the component needs it, and the action does not answer with it
pub fn unanswered() -> Node { <NoteForm save={notes::unanswered::save} /> }
// expect: `pinned` of `Saved`: the action can answer null, and the component does not expect that
pub fn null_answer() -> Node { <NoteForm save={notes::null_answer::save} /> }
// expect: `tone` of `Saved`: the text "Dark" is not one that the component knows
pub fn other_text() -> Node { <NoteForm save={notes::other_text::save} /> }
