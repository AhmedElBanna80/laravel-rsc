// Rust functions that the browser can call. Written by inertia-rsc from each
// function marked #[action]. Do not edit or format this file.
import { serverAction as $serverAction } from 'inertia-rsc/action';

/**
 * Laravel's validation messages, by field.
 */
export type FieldErrors = { [key in string]: Array<string> };

export type FormState = { errors: FieldErrors | null, };

/**
 * An owner adds someone at once, and learns that this person has an account. Where that is not all right, send an
 * invitation by email instead, and say the same to the owner whether there is an account or not.
 */
export const addMember = /* @__PURE__ */ $serverAction<(argument1: string, before: FormState, form: FormData) => Promise<FormState>>('teams::actions::add_member');

/** The team is sealed, but what the visitor may do in it can have changed since. */
export const addTask = /* @__PURE__ */ $serverAction<(argument1: string, before: FormState, form: FormData) => Promise<FormState>>('teams::actions::add_task');

export const addTeam = /* @__PURE__ */ $serverAction<(before: FormState, form: FormData) => Promise<FormState>>('teams::actions::add_team');

export const finishTask = /* @__PURE__ */ $serverAction<(id: number, done: boolean) => Promise<void>>('teams::actions::finish_task');

export const removeMember = /* @__PURE__ */ $serverAction<(id: number) => Promise<void>>('teams::actions::remove_member');

export const removeTask = /* @__PURE__ */ $serverAction<(id: number) => Promise<void>>('teams::actions::remove_task');

export const signIn = /* @__PURE__ */ $serverAction<(before: FormState, form: FormData) => Promise<FormState>>('teams::actions::sign_in');

export const signOut = /* @__PURE__ */ $serverAction<() => Promise<void>>('teams::actions::sign_out');

export const signUp = /* @__PURE__ */ $serverAction<(before: FormState, form: FormData) => Promise<FormState>>('teams::actions::sign_up');
