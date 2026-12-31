// The addresses of the app's pages, for `<Link>` and `useRouter`. Written by inertia-rsc from the
// routes, in the test with `check_links!`. Do not edit or format this file.
export {};

declare module 'inertia-rsc/navigation' {
  interface Addresses {
    path:
      | `/`
      | `/invitations/${string}`
      | `/sign-in`
      | `/sign-up`
      | `/tasks/${string}`
      | `/teams/${string}`;
  }
}
