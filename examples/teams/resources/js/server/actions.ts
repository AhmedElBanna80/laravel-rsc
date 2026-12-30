// Rust functions that the browser can call. Written by inertia-rsc from each
// function marked #[action]. Do not edit or format this file.
import { serverAction as $serverAction } from 'inertia-rsc/action';

/**
 * Laravel's validation messages, by field.
 */
export type FieldErrors = { [key in string]: Array<string> };

export type FormState = { errors: FieldErrors | null, };

/** The page with this button is only for whoever has the link from the email, and sealed the id. */
export const acceptInvitation = /* @__PURE__ */ $serverAction<(argument1: string) => Promise<void>>('teams::actions::accept_invitation');

/** The team is sealed, but what the visitor may do in it can have changed since. */
export const addTask = /* @__PURE__ */ $serverAction<(argument1: string, before: FormState, form: FormData) => Promise<FormState>>('teams::actions::add_task');

export const addTeam = /* @__PURE__ */ $serverAction<(before: FormState, form: FormData) => Promise<FormState>>('teams::actions::add_team');

export const finishTask = /* @__PURE__ */ $serverAction<(id: number, done: boolean) => Promise<void>>('teams::actions::finish_task');

/**
 * It does not look whether there is an account with this address, so the owner cannot learn it from the answer, nor from
 * how long that takes.
 */
export const invite = /* @__PURE__ */ $serverAction<(argument1: string, before: FormState, form: FormData) => Promise<FormState>>('teams::actions::invite');

export const removeMember = /* @__PURE__ */ $serverAction<(id: number) => Promise<void>>('teams::actions::remove_member');

export const removeTask = /* @__PURE__ */ $serverAction<(id: number) => Promise<void>>('teams::actions::remove_task');

export const signIn = /* @__PURE__ */ $serverAction<(before: FormState, form: FormData) => Promise<FormState>>('teams::actions::sign_in');

export const signOut = /* @__PURE__ */ $serverAction<() => Promise<void>>('teams::actions::sign_out');

export const signUp = /* @__PURE__ */ $serverAction<(before: FormState, form: FormData) => Promise<FormState>>('teams::actions::sign_up');

export const withdrawInvitation = /* @__PURE__ */ $serverAction<(id: number) => Promise<void>>('teams::actions::withdraw_invitation');
