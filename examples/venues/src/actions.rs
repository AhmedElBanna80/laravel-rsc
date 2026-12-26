//! What a visitor can do in the guest book. Anyone can call these with any
//! arguments, so each one checks its own input.
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};

use inertia_rsc::{redirect, ActionContext, FormData};
use laravel::validation::{InvalidInput, Validate, ValidationError};
use serde::{Deserialize, Serialize};

inertia_rsc::actions!(add_note, remove_note, like, leave, fail);

#[derive(Clone)]
pub struct Note {
    pub id: u32,
    pub text: String,
}

static NOTES: LazyLock<Mutex<Vec<Note>>> = LazyLock::new(|| {
    Mutex::new(vec![Note {
        id: 1,
        text: "Lovely garden".into(),
    }])
});
static LIKES: AtomicU32 = AtomicU32::new(0);

pub fn notes() -> Vec<Note> {
    NOTES.lock().unwrap().clone()
}

pub fn likes() -> u32 {
    LIKES.load(Ordering::Relaxed)
}

/// The state that `useActionState` keeps in `NoteForm.tsx`.
#[derive(Serialize, Deserialize)]
pub struct NoteState {
    /// Messages by field name.
    errors: Option<InvalidInput>,
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct NewNote {
    #[validate(required, max_length(200))]
    text: String,
}

async fn add_note(
    cx: ActionContext,
    _before: NoteState,
    form: FormData,
) -> laravel::Result<NoteState> {
    let note: NewNote = match form.validate(&cx).await {
        Ok(note) => note,
        Err(ValidationError::Invalid(errors)) => {
            return Ok(NoteState {
                errors: Some(errors),
            })
        }
        Err(error) => return Err(error.into()),
    };
    let mut notes = NOTES.lock().unwrap();
    let id = notes.iter().map(|note| note.id).max().unwrap_or(0) + 1;
    notes.push(Note {
        id,
        text: note.text,
    });
    Ok(NoteState { errors: None })
}

async fn remove_note(_: ActionContext, id: u32) -> laravel::Result<()> {
    NOTES.lock().unwrap().retain(|note| note.id != id);
    Ok(())
}

async fn like(_: ActionContext, by: u32) -> laravel::Result<u32> {
    let by = by.min(1);
    Ok(LIKES.fetch_add(by, Ordering::Relaxed) + by)
}

async fn leave(_: ActionContext) -> laravel::Result<()> {
    Err(redirect("/"))
}

async fn fail(_: ActionContext) -> laravel::Result<()> {
    Err(laravel::Error::msg("the pen has run dry"))
}
