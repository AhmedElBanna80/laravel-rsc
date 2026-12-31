//! What a visitor can do in the guest book. Anyone can call these with any
//! arguments, so each one checks its own input.
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};

use inertia_rsc::{action, redirect, ActionContext, FieldErrors, FormData};
use laravel::http::UploadedFile;
use laravel::validation::Validate;
use serde::{Deserialize, Serialize};

#[derive(Clone)]
pub struct Note {
    pub id: u32,
    pub text: String,
    pub written_by: Option<&'static str>,
    /// The name and size of the photo. This example does not keep the photo itself.
    pub photo: Option<String>,
    /// For the owner of the guest book. Never sent to the browser.
    #[allow(dead_code)]
    pub reported: bool,
}

static NOTES: LazyLock<Mutex<Vec<Note>>> = LazyLock::new(|| {
    Mutex::new(vec![Note {
        id: 1,
        text: "Lovely garden".into(),
        written_by: Some("the gardener"),
        photo: None,
        reported: false,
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
#[inertia_rsc::typescript]
#[derive(Serialize, Deserialize)]
pub struct NoteState {
    errors: Option<FieldErrors>,
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct NewNote {
    #[validate(required, max_length(200))]
    text: String,
    #[validate(max_kilobytes(500))]
    photo: Option<UploadedFile>,
}

/// Write in the guest book.
#[action]
pub async fn add_note(
    _cx: ActionContext,
    _before: NoteState,
    form: FormData,
) -> laravel::Result<NoteState> {
    let note = match form.check::<NewNote>().await? {
        Ok(note) => note,
        Err(errors) => {
            return Ok(NoteState {
                errors: Some(errors),
            })
        }
    };
    let mut notes = NOTES.lock().unwrap();
    let id = notes.iter().map(|note| note.id).max().unwrap_or(0) + 1;
    notes.push(Note {
        id,
        text: note.text,
        written_by: None,
        photo: note
            .photo
            .map(|photo| format!("{}, {} bytes", photo.client_name(), photo.size())),
        reported: false,
    });
    Ok(NoteState { errors: None })
}

/// Anyone may remove any note: this guest book has no users. In an app that has
/// them, this is the place to ask who is calling, with
/// `cx.extract::<Authenticated<User>>().await?`.
#[action]
pub async fn remove_note(_cx: ActionContext, id: u32) -> laravel::Result<()> {
    NOTES.lock().unwrap().retain(|note| note.id != id);
    Ok(())
}

/// Returns the new number of likes.
#[action]
pub async fn like(_cx: ActionContext, by: u32) -> laravel::Result<u32> {
    let by = by.min(1);
    Ok(LIKES.fetch_add(by, Ordering::Relaxed) + by)
}

#[action]
pub async fn leave(_cx: ActionContext) -> laravel::Result<()> {
    redirect("/")
}

#[action]
pub async fn fail(_cx: ActionContext) -> laravel::Result<()> {
    Err(laravel::Error::msg("the pen has run dry"))
}

/// The state that `useActionState` keeps in `StepsLayout.tsx`.
#[inertia_rsc::typescript]
#[derive(Serialize, Deserialize)]
pub struct StepState {
    said: Option<String>,
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct Step {
    say: Option<String>,
    to: Option<u32>,
}

/// Say something, or go on to another step.
#[action]
pub async fn next_step(
    _cx: ActionContext,
    _before: StepState,
    form: FormData,
) -> laravel::Result<StepState> {
    let Step { say, to } = form.validate().await?;
    match say {
        Some(said) if !said.is_empty() => Ok(StepState { said: Some(said) }),
        _ => redirect(format!("/steps?at={}", to.unwrap_or(2))),
    }
}
