// Rust functions that the browser can call. Written by inertia-rsc from each
// function marked #[action]. Do not edit or format this file.
import { serverAction as $serverAction } from 'inertia-rsc/action';

/**
 * Laravel's validation messages, by field.
 */
export type FieldErrors = { [key in string]: Array<string> };

export type ReviewState = { errors: FieldErrors | null, };

/**
 * What a visitor thinks of a movie.
 */
export type Score = "like" | "like_very_much";

export const addReview = /* @__PURE__ */ $serverAction<(movie: number, before: ReviewState, form: FormData) => Promise<ReviewState>>('movies::actions::add_review');

/** Like a movie, like it very much, or take that back. */
export const rate = /* @__PURE__ */ $serverAction<(movie: number, score: Score | null) => Promise<void>>('movies::actions::rate');
