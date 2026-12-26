// The Rust functions that this app's pages can call. Written by inertia-rsc from
// each function marked #[action]. Do not edit.

/**
 * Laravel's validation messages, by field.
 */
export type FieldErrors = { [key in string]: Array<string> };

/**
 * The state that `useActionState` keeps in `NoteForm.tsx`.
 */
export type NoteState = { errors: FieldErrors | null, };

/** Write in the guest book. */
export type AddNote = (before: NoteState, form: FormData) => Promise<NoteState>;

export type Fail = () => Promise<void>;

export type Leave = () => Promise<void>;

/** Returns the new number of likes. */
export type Like = (by: number) => Promise<number>;

/**
 * Anyone may remove any note: this guest book has no users. In an app that has
 * them, this is the place to ask who is calling, with
 * `cx.extract::<Authenticated<User>>().await?`.
 */
export type RemoveNote = (id: number) => Promise<void>;
