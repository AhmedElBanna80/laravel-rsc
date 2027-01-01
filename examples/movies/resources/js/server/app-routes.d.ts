// The addresses of the app's pages, for `<Link>` and `useRouter`. Written by inertia-rsc from the
// routes, in the test with `check_links!`. Do not edit or format this file.
export {};
export type Search = { q: string, genre: string, sort: Sort, };
export type Sort = "title" | "rating" | "reviews";

declare module 'inertia-rsc/navigation' {
  interface Addresses {
    path:
      | `/`
      | `/ask`
      | `/movies/${string}`;
    /** What `href` takes, by the route. */
    queries: {
      '/': Search;
    };
  }
}
