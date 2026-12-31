// Rust functions that the browser can call. Written by inertia-rsc from each
// function marked #[action]. Do not edit or format this file.
import { serverAction as $serverAction } from 'inertia-rsc/action';

/**
 * Laravel's validation messages, by field.
 */
export type FieldErrors = { [key in string]: Array<string> };

/**
 * The state that `useActionState` keeps in `NoteForm.tsx`.
 */
export type NoteState = { errors: FieldErrors | null, };

/**
 * The state that `useActionState` keeps in `StepsLayout.tsx`.
 */
export type StepState = { said: string | null, };

/** Write in the guest book. */
export const addNote = /* @__PURE__ */ $serverAction<(before: NoteState, form: FormData) => Promise<NoteState>>('venues::actions::add_note');

export const fail = /* @__PURE__ */ $serverAction<() => Promise<void>>('venues::actions::fail');

export const leave = /* @__PURE__ */ $serverAction<() => Promise<void>>('venues::actions::leave');

/** Returns the new number of likes. */
export const like = /* @__PURE__ */ $serverAction<(by: number) => Promise<number>>('venues::actions::like');

/** Say something, or go on to another step. */
export const nextStep = /* @__PURE__ */ $serverAction<(before: StepState, form: FormData) => Promise<StepState>>('venues::actions::next_step');

/**
 * Anyone may remove any note: this guest book has no users. In an app that has
 * them, this is the place to ask who is calling, with
 * `cx.extract::<Authenticated<User>>().await?`.
 */
export const removeNote = /* @__PURE__ */ $serverAction<(id: number) => Promise<void>>('venues::actions::remove_note');
