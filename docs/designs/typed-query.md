# The part of an address after the question mark has one type

For [issue 86](https://github.com/AhmedElBanna80/laravel-rsc/issues/86). Built in 1.23.

## Before

A page reads its query with Laravel: `#[laravel::query] struct Search { … }`, and `Query(search): Query<Search>` in the handler. That part has a type.
Everything that writes such an address was text: `format!("/?genre={}", genre)` in an `.rsx` file, where `&` in a genre breaks it, and
`router.get('/', { q, sort })` in a client component. Nobody noticed a wrong name or value: the page shows its default.

## Goal

The same struct is for the links too. Rust's compiler checks them in `.rsx` files, and TypeScript in client components. In Next.js `typedRoutes`
checks only the path.

## How it looks

```rust
#[page_query("/")]
#[derive(Clone)]
pub struct Search {
    #[default]
    pub q: String,
    #[default]
    pub genre: String,
    #[default]
    pub sort: Sort, // an enum with #[typescript], Serialize, Deserialize and Laravel's Enum
}

async fn movies(rsc: Rsc, Query(search): Query<Search>) -> … // as before

// In an .rsx file. What is equal to the default is left out.
<Link href={Search { sort: Sort::Rating, ..search.clone() }.href()}>Best rated</Link>
```

```ts
router.visit(href('/', { q: text, sort: 'rating' }));          // 'ratings' does not compile
router.visit(href('/films/{film}', { page: 2 }, { film: 7 })); // the third has the parameters of the path
```

## How it works

- **`#[page_query(path)]`** is one attribute: it adds `#[laravel::query]`, `Serialize` and the TypeScript type, and registers the struct, as
  `#[action]` does. It makes `href`, with an argument for each `{…}` of the path, so a forgotten one does not compile.
- **The default is what Laravel reads from an empty address.** A derived `Default` would have 0 for `#[default = 1]`, and `href` would leave out the
  wrong things. So the macro writes `Default`, and refuses a field without a fallback.
- **`href`** leaves out what is equal to the default, and blank values, since Laravel reads those as the default. Lists are `tags[]=a&tags[]=b`.
- **`check_links!`** writes the types into `app-routes.d.ts`, next to the paths. It fails when the app lacks the route, when a route has
  two structs, when two different types have one name, and when a default holds an object, which cannot be in an address.
- **`href` in TypeScript** has the route as its key, and each field is optional. It does not know the defaults: what you give is in the
  address, except `undefined`, `null` and `''`.

## What it does not do

- It does not stop anyone from writing an address as text, and does not check the names in one. TypeScript cannot look into `/?${string}`.
- No hook that reads the query with its type. The page has read it, and gives its client components what they need as props.
- `check_links!` sees that the route exists, not that its handler reads this struct. Rust cannot tell which arguments a handler has.
- No enum of Rust as a prop of a client component: the movie app still writes the names of the orders for its search box. Importing them
  from `app-routes.d.ts` would make `client-props.json` out of date at each new page.

## What could go wrong

1. `href` writes something that `Query` reads in another way. Against it: a test sends such addresses through a real route and compares: `&`, `+`,
   `%`, spaces, letters with accents, `false`, lists, `0.1` as an `f32`, and a path parameter with `/` in it. Laravel removes spaces around a
   text, so those do not come back.
2. An object in an `Option` or an empty list is not in the default, so `check_links!` does not see it. `href` stops with its name.
