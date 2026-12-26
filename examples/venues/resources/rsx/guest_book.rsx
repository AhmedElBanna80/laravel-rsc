// The guest book: forms and buttons that call the functions in src/actions.rs.
use inertia_rsc::Node;

use crate::actions::{self, add_note, fail, leave, remove_note};

pub fn guest_book() -> Node {
    <main className="page">
        <h1>Guest book</h1>
        <ul className="notes">
            {actions::notes().into_iter().map(|note| <li key={note.id}>
                <span>{note.text}</span>
                {note.photo.map(|photo| <small className="photo muted">{photo}</small>)}
                <form action={remove_note.bind(note.id)}>
                    <SubmitButton label="Remove" />
                </form>
            </li>)}
        </ul>
        <LatestNote note={actions::notes().last()} />
        <NoteForm save={add_note} />
        <LikeButton likes={actions::likes()} />
        <form action={leave} className="leave"><SubmitButton label="Leave" /></form>
        <form action={fail} className="fail"><SubmitButton label="Fail" /></form>
        <Suspense fallback={<p className="counting">Counting…</p>}>
            <Summary />
        </Suspense>
    </main>
}

async fn Summary() -> Node {
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    <p className="summary">{format!("{} notes in total", actions::notes().len())}</p>
}
