//! The `#[action]`, `#[typescript]`, `#[page_query]`, `#[use_cache]` and `#[once_per_request]` attributes. Use it through the `inertia-rsc` crate.

mod page_query;
mod shape;

use proc_macro::TokenStream;
use proc_macro2::{Delimiter, TokenTree};
use quote::{quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{
    parse_macro_input, Data, DeriveInput, Error, Expr, ExprLit, FnArg, ItemFn, Lit, LitStr, Meta,
    Pat, ReturnType, Type,
};

/// Let the browser call this function.
///
/// Its first argument is an `ActionContext`. The others, at most six, are what
/// the browser sends. It returns a `laravel::Result`.
///
/// The name of the function becomes a value for a prop, not a function you can
/// call in Rust: `<form action={remove_note.bind(note.id)}>`. Put what other Rust
/// code needs as well in a function of its own.
///
/// That value is a constant, so in a file that has or imports an action called
/// `like`, Rust refuses `let like = ...`: choose another name for the variable.
///
/// **Anyone can call it, with any arguments**, also when no page shows it. It
/// must check itself what the visitor may do, and validate what it gets.
#[proc_macro_attribute]
pub fn action(options: TokenStream, item: TokenStream) -> TokenStream {
    let options = proc_macro2::TokenStream::from(options);
    let function = parse_macro_input!(item as ItemFn);
    expand(options, function)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// For a struct or enum that an action takes or returns: its TypeScript type is written
/// next to the action. Put it above `#[derive(...)]`.
///
/// The object that a client component declares for it is compared with it field by field, when the
/// action is passed to the component and the app is built. `cargo check` does not do that yet.
///
/// An enum without data is also a value for a prop such as `'title' | 'rating'`. The build stops when the component does not know
/// one of its names.
///
/// The type follows serde's attributes. Those of the crate ts-rs, such as
/// `#[ts(optional)]`, work as well.
#[proc_macro_attribute]
pub fn typescript(options: TokenStream, item: TokenStream) -> TokenStream {
    if !options.is_empty() {
        let options = proc_macro2::TokenStream::from(options);
        let error = Error::new(options.span(), "#[typescript] takes no options");
        return error.into_compile_error().into();
    }
    let mut item = parse_macro_input!(item as syn::DeriveInput);
    without_last_commas(&mut item);
    let shape = shape::of(&item);
    let prop = shape::prop(&item);
    quote! {
        #[derive(::inertia_rsc::ts_rs::TS)]
        #[ts(crate = "::inertia_rsc::ts_rs")]
        #item
        #shape
        #prop
    }
    .into()
}

/// As in `#[serde(rename = "p",)]`, which rustfmt writes when it breaks a line: ts-rs forgets the whole attribute then.
fn without_last_commas(item: &mut syn::DeriveInput) {
    let of_parts: Vec<_> = match &mut item.data {
        syn::Data::Struct(data) => data
            .fields
            .iter_mut()
            .map(|field| &mut field.attrs)
            .collect(),
        syn::Data::Enum(data) => {
            let variants = data.variants.iter_mut();
            variants
                .flat_map(|variant| {
                    let fields = variant.fields.iter_mut().map(|field| &mut field.attrs);
                    std::iter::once(&mut variant.attrs).chain(fields)
                })
                .collect()
        }
        syn::Data::Union(_) => Vec::new(),
    };
    for attribute in item.attrs.iter_mut().chain(of_parts.into_iter().flatten()) {
        let syn::Meta::List(list) = &mut attribute.meta else {
            continue;
        };
        let mut tokens: Vec<_> = list.tokens.clone().into_iter().collect();
        if list.path.is_ident("serde")
            && matches!(tokens.last(), Some(TokenTree::Punct(last)) if last.as_char() == ',')
        {
            tokens.pop();
            list.tokens = tokens.into_iter().collect();
        }
    }
}

/// What a page reads from its address after the question mark, such as filters and a page number:
/// `searchParams` in Next.js, with one type for the page and for the links to it.
///
/// ```ignore
/// #[page_query("/")]
/// pub struct Search {
///     #[default]
///     pub genre: String,
///     #[default = 1]
///     pub page: u32,
/// }
///
/// async fn movies(rsc: Rsc, Query(search): Query<Search>) -> laravel::Result<Page> { … }
///
/// <Link href={Search { genre: "Crime".into(), ..Default::default() }.href()}>Crime</Link>
/// ```
///
/// - It is a [`#[laravel::query]`](https://docs.rs/laravel-rust), read with Laravel's `Query`. This adds that, `Serialize`, `Default`
///   and the TypeScript type, so derive none of them.
/// - **Each field has a fallback**: `#[default]`, `#[default = 1]` or `Option`. `href` leaves out what is equal to it.
/// - With `{…}` in the path, `href` takes a value for each, in their order: `#[page_query("/films/{film}")]` has `.href(film.id)`.
/// - Fields are numbers, texts, bools, enums without data, `Option` and `Vec` of these. An enum has `#[typescript]`, and derives
///   `Serialize`, `Deserialize` and Laravel's `Enum`.
/// - `check_links!` fails when the app has no such route, and writes the type for `href` of `inertia-rsc/navigation`.
/// - Laravel removes spaces around a text, and reads an empty one as its fallback.
#[proc_macro_attribute]
pub fn page_query(path: TokenStream, item: TokenStream) -> TokenStream {
    let path = parse_macro_input!(path as LitStr);
    let item = parse_macro_input!(item as DeriveInput);
    page_query::expand(&path, &item)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Keep what this function returns in Laravel's cache, like Next.js's `'use cache'`. For a
/// component, or for a function that reads data:
///
/// ```ignore
/// #[use_cache]
/// async fn Reviews(props: ReviewsProps) -> laravel::Result<Node> {
///     cache_tag(format!("film:{}", props.film));
///     cache_life(CacheLife::HOURS);
///     let reviews = data::reviews(props.film).await?;
///     Ok(<ul>{reviews.iter().map(|review| <li key={review.id}>{&review.body}</li>)}</ul>)
/// }
/// ```
///
/// - **The arguments are the key**, so they implement `Serialize`, and are owned. A field that
///   serde skips, or that a model hides, is not in the key. So are the
///   language, the address of the site and the program itself. **Pass in whatever else the
///   result depends on**, above all who is signed in: everyone else with the same arguments
///   gets the same result. A call such as `context::get(…)` in the function itself, written with
///   its module, does not compile. When a value from `laravel::context` or the CSP nonce is in the result,
///   it is not stored, and Laravel's log says so. Numbers, short texts and hidden values are
///   not noticed.
/// - Props with `children`, or another field of type `Node`, have `#[derive(CacheProps)]`
///   instead. That content is passed through: it is not cached, nor part of the key.
/// - The function may run after the response. It is an `async fn` that returns a
///   `laravel::Result`. A failure is not kept.
/// - The first visitor waits for the whole component, with its slow parts, so put a
///   `<Suspense>` around it.
/// - It takes the tags of everything cached that it uses, and without a `cache_life` of its
///   own also the shortest time.
/// - `#[use_cache(private)]` is Next.js's `'use cache: private'`: each visitor has a result of
///   their own, by their session, so the function may use `context::get(…)`. Signing in or out
///   ends it. In a [`macro@stored_page`] it is left out, like what comes after `connection()`.
/// - `#[use_cache(store = "redis")]` keeps it in that store of `config/cache`, for what Next.js
///   does with `'use cache: remote'` and `cacheHandlers`.
#[proc_macro_attribute]
pub fn use_cache(options: TokenStream, item: TokenStream) -> TokenStream {
    let options = proc_macro2::TokenStream::from(options);
    let function = parse_macro_input!(item as ItemFn);
    expand_cached(options, function)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Run this function once for each request, however many components call it. Like React's
/// `cache`, which Next.js uses for this:
///
/// ```ignore
/// #[once_per_request]
/// pub async fn film(id: u32) -> laravel::Result<Film> {
///     Film::find_or_fail(id).await
/// }
/// ```
///
/// - Calls with the same arguments get a clone of the same result, also a failure. Calls at the
///   same time wait for the same work. Arguments implement `Serialize`, and are owned.
///   Return an `Arc` if a clone is expensive.
/// - The page that is refreshed after an action reads again. So does everything after an
///   `update_tag`. An action that changes something without one keeps what it has read.
/// - A [`macro@use_cache`] function does not see what was read around it, as in Next.js. It has
///   values of its own while it is made. In a task that it spawns, only a call made before
///   that has them: `spawn(film(1))`, not `spawn(async { film(1).await })`.
///
/// Those last two are what Laravel's own `#[laravel::once]` does not do. **Do not use that one
/// for data that is shown in a cached component**: old data could be cached for everyone.
///
/// The function must not call itself with the same arguments: it would wait forever. It works
/// where Laravel's helpers do, also in a command or a job, for as long as that runs.
#[proc_macro_attribute]
pub fn once_per_request(options: TokenStream, item: TokenStream) -> TokenStream {
    let options = proc_macro2::TokenStream::from(options);
    let function = parse_macro_input!(item as ItemFn);
    expand_once(options, function)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// The page of this handler is the same for everyone, so it is made once and stored, like a
/// static page of Next.js. Laravel's cache has it, and the handler and Node do not run for
/// the visitors after the first:
///
/// ```ignore
/// #[stored_page]
/// async fn photo(rsc: Rsc, Params(id): Params<u32>) -> laravel::Result<Page> {
///     cache_life(CacheLife::HOURS); // `revalidate`
///     cache_tag(format!("photo:{id}"));
///     let content = rsc.render(gallery::photo(data::photo(id).await?)).await?;
///     Ok(inertia::render("Show", props! { content => content }))
/// }
/// ```
///
/// - **It is made as for a guest**, without cookies and without a session, also when the one who
///   asks is signed in. So are the props that Inertia shares, such as `auth.user`. A part that is of
///   one visitor is a component in a `<Suspense>` that first calls `connection().await`. The page
///   has the fallback there, and the browser then asks for the visitor's own page, with their
///   props. That is partial prerendering, and it is not done for a page without such a part.
/// - It waits for all other slow parts, so visitors never see those load. Because the visitor's own
///   page runs the handler, make what is slow in it a [`macro@use_cache`] function.
/// - It expires with `cache_life` and with the tags of everything cached in it. `revalidate_path`
///   expires one address or a whole route.
/// - An address with a query, a crawler, a page in a `<Slot>` and an action get a page of their own.
///   So does an editor in draft mode. Only answers with status 200 are kept.
/// - `#[stored_page(paths = function)]` is `generateStaticParams`: an `async fn` that returns a
///   `laravel::Result<Vec<String>>` of addresses, for `store_pages`.
/// - `#[stored_page(static)]` is `ensureStatic`: it is an error when a part of the page waits for the
///   visitor. With `APP_DEBUG=true` and in `store_pages` the page fails; otherwise it is reported.
/// - `#[stored_page(cdn)]` lets a CDN keep the page too, as Next.js does for a static page: with
///   `s-maxage` and `stale-while-revalidate` from `cache_life`. A page with a part for the
///   visitor, or with a CSP nonce, still comes from the app each time. **Tell the CDN when the page
///   changes**, with `on_expire`. And the page
///   must depend on nothing but its address: not on a language from a cookie or a header.
///   Only the site at `APP_URL` is kept, so the CDN has to pass on that host and scheme.
///   Have the CDN pass by who has the cookie of draft mode, `rsc_draft`.
/// - While Vite's dev server runs, the page is made for each visit, but still as for a guest.
///
/// Another attribute that reads the handler's arguments goes below this one.
#[proc_macro_attribute]
pub fn stored_page(options: TokenStream, item: TokenStream) -> TokenStream {
    let options = proc_macro2::TokenStream::from(options);
    let function = parse_macro_input!(item as ItemFn);
    expand_stored(options, function)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// `Auth` of `laravel::Auth<User>`, and also of `Option<Auth<User>>`.
fn last_name(argument: &Type) -> Option<&syn::PathSegment> {
    let Type::Path(path) = argument else {
        return None;
    };
    let last = path.path.segments.last()?;
    match &last.arguments {
        syn::PathArguments::AngleBracketed(inner) if last.ident == "Option" => {
            match inner.args.first()? {
                syn::GenericArgument::Type(inner) => last_name(inner),
                _ => None,
            }
        }
        _ => Some(last),
    }
}

/// Arguments that only a visitor has.
const OF_A_VISITOR: [&str; 6] = [
    "Session",
    "Auth",
    "Authenticated",
    "Consent",
    "Cookies",
    "Flash",
];

fn expand_stored(
    options: proc_macro2::TokenStream,
    function: ItemFn,
) -> syn::Result<proc_macro2::TokenStream> {
    let (mut paths, mut cdn, mut fixed) = (None, false, false);
    let read = syn::meta::parser(|option| {
        if option.path.is_ident("cdn") {
            cdn = true;
            return Ok(());
        }
        if option.path.is_ident("static") {
            fixed = true;
            return Ok(());
        }
        if !option.path.is_ident("paths") {
            return Err(option.error("the options of #[stored_page] are `paths = function`, `static` and `cdn`: call `cache_life(...)` and `cache_tag(...)` in the handler"));
        }
        paths = Some(option.value()?.parse::<syn::ExprPath>()?);
        Ok(())
    });
    syn::parse::Parser::parse2(read, options)?;
    for argument in &function.sig.inputs {
        let FnArg::Typed(argument) = argument else {
            continue;
        };
        let Some(last) = last_name(&argument.ty) else {
            continue;
        };
        if OF_A_VISITOR.iter().any(|name| last.ident == name) {
            let message = format!("`{}` is of one visitor, and a `#[stored_page]` is for everyone: read it in a component in a `<Suspense>`, with `connection().await.extract::<{0}>().await?`", last.ident);
            return Err(Error::new(argument.ty.span(), message));
        }
    }
    let Wrapped {
        function,
        attributes,
        visibility,
        name,
        names,
        types,
    } = wrap(function, "stored_page")?;
    let output = &function.sig.output;
    let text = name.to_string().replace("r#", "");
    let paths = match paths {
        Some(paths) => quote!(::std::option::Option::Some(|| ::std::boxed::Box::pin(#paths()))),
        None => quote!(::std::option::Option::None),
    };
    Ok(quote! {
        #(#attributes)*
        #visibility async fn #name(#(#names: #types),*) #output {
            #function
            ::inertia_rsc::run_stored_page(make(#(#names),*)).await
        }
        ::inertia_rsc::inventory::submit! {
            ::inertia_rsc::StoredHandler { module: module_path!(), name: #text, paths: #paths, cdn: #cdn, is_static: #fixed }
        }
    })
}

fn expand_once(
    options: proc_macro2::TokenStream,
    function: ItemFn,
) -> syn::Result<proc_macro2::TokenStream> {
    if !options.is_empty() {
        let message = "#[once_per_request] takes no options";
        return Err(Error::new(options.span(), message));
    }
    let Wrapped {
        function,
        attributes,
        visibility,
        name,
        names,
        types,
    } = wrap(function, "once_per_request")?;
    let calls = names.iter().zip(&types).map(|(name, ty)| {
        // An error about the type is then shown at the argument.
        quote_spanned!(ty.span()=> .argument(&#name))
    });
    let output = match &function.sig.output {
        ReturnType::Default => quote!(()),
        ReturnType::Type(_, output) => quote!(#output),
    };
    // Not an `async fn`: where the call is made matters, and not where it is awaited.
    Ok(quote! {
        #(#attributes)*
        #visibility fn #name(#(#names: #types),*)
            -> impl ::std::future::Future<Output = #output> + ::std::marker::Send + 'static
        {
            #function
            ::inertia_rsc::OnceCall::new()
                #(#calls)*
                .run(make, move || make(#(#names),*))
        }
    })
}

/// A function that is put inside another one with its name.
struct Wrapped {
    /// Is called `make` now.
    function: ItemFn,
    /// Documentation, `#[allow]` and the like are for the function that others see.
    attributes: Vec<syn::Attribute>,
    visibility: syn::Visibility,
    name: syn::Ident,
    names: Vec<syn::Ident>,
    types: Vec<Type>,
}

fn wrap(mut function: ItemFn, attribute: &str) -> syn::Result<Wrapped> {
    let signature = &function.sig;
    let fail = |span, message: &str| {
        Err(Error::new(
            span,
            format!("a `#[{attribute}]` function {message}"),
        ))
    };
    if signature.asyncness.is_none() {
        return fail(signature.fn_token.span, "is an `async fn`, as in Next.js");
    }
    if !signature.generics.params.is_empty() {
        let message = "cannot be generic, and owns its arguments";
        return fail(signature.generics.span(), message);
    }
    let mut types = Vec::new();
    for argument in &signature.inputs {
        let FnArg::Typed(argument) = argument else {
            return fail(argument.span(), "is not a method");
        };
        if let Type::Reference(reference) = &*argument.ty {
            let life = reference.lifetime.as_ref();
            if life.is_none_or(|life| life.ident != "static") {
                let message = "may run longer than its caller waits, so it owns its arguments: take a `String` and not a `&str`";
                return fail(reference.span(), message);
            }
        }
        types.push((*argument.ty).clone());
    }
    let names = (0..types.len()).map(|at| quote::format_ident!("argument{at}"));
    let make = quote::format_ident!("make");
    Ok(Wrapped {
        names: names.collect(),
        types,
        visibility: std::mem::replace(&mut function.vis, syn::Visibility::Inherited),
        attributes: std::mem::take(&mut function.attrs),
        name: std::mem::replace(&mut function.sig.ident, make),
        function,
    })
}

struct CacheOptions {
    private: bool,
    store: Option<LitStr>,
}

impl CacheOptions {
    fn read(options: proc_macro2::TokenStream) -> syn::Result<Self> {
        let mut found = Self {
            private: false,
            store: None,
        };
        syn::parse::Parser::parse2(
            syn::meta::parser(|option| {
                if option.path.is_ident("private") {
                    found.private = true;
                    Ok(())
                } else if option.path.is_ident("store") {
                    found.store = Some(option.value()?.parse()?);
                    Ok(())
                } else {
                    Err(option.error("the options of #[use_cache] are `private` and `store = \"...\"`: call `cache_life(...)` and `cache_tag(...)` in the function"))
                }
            }),
            options,
        )?;
        Ok(found)
    }
}

fn expand_cached(
    options: proc_macro2::TokenStream,
    function: ItemFn,
) -> syn::Result<proc_macro2::TokenStream> {
    let CacheOptions { private, store } = CacheOptions::read(options)?;
    if matches!(function.sig.output, ReturnType::Default) {
        let message = "a `#[use_cache]` function returns a `laravel::Result<...>`";
        return Err(Error::new(function.sig.span(), message));
    }
    refuse_request_helpers(quote!(#function), private)?;
    let Wrapped {
        function,
        attributes,
        visibility,
        name,
        names,
        types,
    } = wrap(function, "use_cache")?;
    let calls = names.iter().zip(&types).map(|(name, ty)| {
        // An error about the type is then shown at the argument.
        quote_spanned!(ty.span()=> .argument(&mut #name))
    });
    let output = &function.sig.output;
    let private = private.then(|| quote!(.private()));
    let store = store.map(|store| quote!(.store(#store)));
    Ok(quote! {
        #(#attributes)*
        #visibility async fn #name(#(mut #names: #types),*) #output {
            #function
            ::inertia_rsc::CacheCall::new(&make, concat!(line!(), ":", column!()))
                #private
                #store
                #(#calls)*
                .run(move || make(#(#names),*))
                .await
        }
    })
}

/// What Laravel's helpers read from the request without an argument: module, function, and what
/// to do instead. Only calls written in the function itself are seen here, with the module.
const REQUEST_HELPERS: &[(&str, &str, &str)] = &[
    ("context", "get", PASS_IN),
    ("context", "get_hidden", PASS_IN),
    ("context", "all", PASS_IN),
    ("context", "has", PASS_IN),
    ("session", "csrf_token", PASS_THROUGH),
    ("session", "csrf_field", PASS_THROUGH),
    ("view", "csp_nonce", PASS_THROUGH),
    (
        "Redirect",
        "back",
        "it leads to the page that one visitor came from",
    ),
    ("laravel", "once", ONCE),
    ("laravel", "once_for", ONCE),
];
const PASS_IN: &str = "call it outside the function, and pass the value in as an argument";
const PASS_THROUGH: &str =
    "it is another one for each visitor: use it outside the function, or in the `children`";
const ONCE: &str = "it may have old data from before a change: use `#[once_per_request]`";

/// Like the error for `cookies()` in Next.js's `'use cache'`.
fn refuse_request_helpers(code: proc_macro2::TokenStream, private: bool) -> syn::Result<()> {
    let tokens: Vec<_> = code.into_iter().collect();
    for (at, token) in tokens.iter().enumerate() {
        if let TokenTree::Group(group) = token {
            refuse_request_helpers(group.stream(), private)?;
        }
        let [TokenTree::Ident(module), TokenTree::Punct(a), TokenTree::Punct(b), TokenTree::Ident(function), after, ..] =
            &tokens[at..]
        else {
            continue;
        };
        // `once(` or `get::<`
        let called = match after {
            TokenTree::Group(group) => group.delimiter() == Delimiter::Parenthesis,
            TokenTree::Punct(punct) => punct.as_char() == ':',
            _ => false,
        };
        if !called || a.as_char() != ':' || b.as_char() != ':' {
            continue;
        }
        // `data::context::get` is the app's own.
        let before = tokens[..at].iter().rev().take(3).collect::<Vec<_>>();
        let elsewhere = match before.as_slice() {
            [TokenTree::Punct(a), TokenTree::Punct(b), TokenTree::Ident(parent)] => {
                a.as_char() == ':'
                    && b.as_char() == ':'
                    && parent != "laravel"
                    && !(parent == "http" && module == "Redirect")
            }
            _ => false,
        };
        if elsewhere {
            continue;
        }
        let helper = REQUEST_HELPERS
            .iter()
            .find(|(within, name, _)| module == within && function == name);
        // Of one visitor then, but still of more than one request.
        let allowed = |name: &str| {
            private && matches!(name, "get" | "all" | "has" | "csrf_token" | "csrf_field")
        };
        if let Some((within, name, instead)) = helper.filter(|(_, name, _)| !allowed(name)) {
            let message = format!("`{within}::{name}` belongs to one request, and a `#[use_cache]` function is for all visitors: {instead}");
            return Err(Error::new(function.span(), message));
        }
    }
    Ok(())
}

/// For the props of a [`macro@use_cache`] component that have a field of type `Node`, such
/// as `children`. The other fields implement `Serialize`. Without such a field, derive
/// `Serialize` instead.
#[proc_macro_derive(CacheProps)]
pub fn cache_props(item: TokenStream) -> TokenStream {
    let item = parse_macro_input!(item as DeriveInput);
    let name = &item.ident;
    let Data::Struct(data) = &item.data else {
        let error = Error::new(item.ident.span(), "#[derive(CacheProps)] is for a struct");
        return error.into_compile_error().into();
    };
    let fields: Vec<_> = data.fields.members().collect();
    let (generics, arguments, conditions) = item.generics.split_for_impl();
    quote! {
        impl #generics ::inertia_rsc::CacheProps for #name #arguments #conditions {
            fn key(&self) -> ::laravel::Result<::std::string::String> {
                let keys: ::std::vec::Vec<::std::string::String> = ::std::vec![
                    #(::inertia_rsc::CacheProps::key(&self.#fields)?),*
                ];
                ::inertia_rsc::CacheProps::key(&keys)
            }
            fn take(&mut self, passed: &mut ::std::vec::Vec<::inertia_rsc::Node>) {
                #(::inertia_rsc::CacheProps::take(&mut self.#fields, passed);)*
            }
        }
    }
    .into()
}

fn expand(
    options: proc_macro2::TokenStream,
    mut function: ItemFn,
) -> syn::Result<proc_macro2::TokenStream> {
    if !options.is_empty() {
        return Err(Error::new(options.span(), "#[action] takes no options"));
    }
    let signature = &function.sig;
    if signature.asyncness.is_none() {
        return Err(Error::new(
            signature.fn_token.span,
            "an action is an `async fn`",
        ));
    }
    if !signature.generics.params.is_empty() {
        return Err(Error::new(
            signature.generics.span(),
            "an action cannot be generic",
        ));
    }
    let ReturnType::Type(_, output) = &signature.output else {
        return Err(Error::new(
            signature.span(),
            "an action returns a `laravel::Result<...>`",
        ));
    };
    if signature.inputs.is_empty() {
        let message = "the first argument of an action is `cx: ActionContext`";
        return Err(Error::new(signature.paren_token.span.join(), message));
    }

    let mut types = Vec::new();
    let mut names = Vec::new();
    for (at, argument) in signature.inputs.iter().enumerate().skip(1) {
        let FnArg::Typed(argument) = argument else {
            return Err(Error::new(argument.span(), "an action is not a method"));
        };
        types.push(&argument.ty);
        names.push(match &*argument.pat {
            Pat::Ident(name) => name.ident.to_string(),
            _ => format!("argument{at}"),
        });
    }

    let docs: Vec<String> = function.attrs.iter().filter_map(doc_line).collect();
    let docs = docs.join("\n");
    let visibility = std::mem::replace(&mut function.vis, syn::Visibility::Inherited);
    let name = &function.sig.ident;
    let text = name.to_string().replace("r#", "");
    let doc = &docs;
    Ok(quote! {
        #[doc = #doc]
        #[allow(non_upper_case_globals)]
        #visibility const #name: ::inertia_rsc::Action<fn(#(#types),*) -> #output> = {
            #function
            ::inertia_rsc::inventory::submit! {
                ::inertia_rsc::Registered {
                    module: module_path!(),
                    name: #text,
                    docs: #docs,
                    arguments: &[#(#names),*],
                    run: |cx, args| ::inertia_rsc::run_action(#name, cx, args),
                    types: |types| ::inertia_rsc::action_types(#name, types),
                    state: |sent| ::inertia_rsc::action_state(#name, sent),
                }
            }
            ::inertia_rsc::Action::new(module_path!(), #text)
        };
    })
}

fn doc_line(attribute: &syn::Attribute) -> Option<String> {
    match &attribute.meta {
        Meta::NameValue(meta) if meta.path.is_ident("doc") => match &meta.value {
            Expr::Lit(ExprLit {
                lit: Lit::Str(line),
                ..
            }) => {
                let line = line.value();
                Some(line.strip_prefix(' ').unwrap_or(&line).to_owned())
            }
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(body: proc_macro2::TokenStream) -> Option<String> {
        let function = syn::parse2(quote!(async fn f() -> laravel::Result<String> { #body }));
        let result = expand_cached(quote!(), function.unwrap());
        result.err().map(|error| error.to_string())
    }

    #[test]
    fn a_stored_page_takes_nothing_of_one_visitor() {
        let refused = |argument: proc_macro2::TokenStream| {
            let function =
                syn::parse_quote!(async fn page(rsc: Rsc, own: #argument) -> Result<Page> {});
            let error = expand_stored(quote!(), function).err()?;
            Some(error.to_string())
        };
        for argument in [
            quote!(Consent),
            quote!(inertia_rsc::Consent),
            quote!(Auth<User>),
            quote!(Option<Consent>),
            quote!(Option<Auth<User>>),
        ] {
            let message =
                refused(argument.clone()).unwrap_or_else(|| panic!("{argument} is accepted"));
            assert!(message.contains("is of one visitor"), "{message}");
        }
        for argument in [quote!(Params<u32>), quote!(Option<Page>)] {
            assert_eq!(refused(argument), None);
        }
    }

    #[test]
    fn helpers_of_the_request_are_refused_in_a_cached_function() {
        for body in [
            quote!(Ok(laravel::context::get("name").unwrap_or_default())),
            quote!(Ok(context::get::<String>("name").unwrap_or_default())),
            quote!(match () {
                () => Ok(format!("{}", session::csrf_token()?)),
            }),
            quote!(laravel::once(|| async { Ok(String::new()) }).await),
            quote!(::laravel::once(|| async { Ok(String::new()) }).await),
            quote!({
                laravel::http::Redirect::back();
                Ok(String::new())
            }),
        ] {
            let message = refused(body.clone()).unwrap_or_else(|| panic!("{body} is accepted"));
            assert!(message.contains("belongs to one request"), "{message}");
        }
    }

    #[test]
    fn other_functions_with_such_a_name_are_not() {
        for body in [
            quote!(Ok(prices.get("name"))),
            quote!(Ok(context.get("name"))),
            quote!(Ok(context::getter("name"))),
            quote!(data::context::get(1).await),
            quote!(crate::view::csp_nonce()),
            quote!(Ok(laravel::url::to("/"))),
        ] {
            assert_eq!(refused(body), None);
        }
    }
}
