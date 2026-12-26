//! The `#[action]`, `#[typescript]` and `#[use_cache]` attributes. Use it through the `inertia-rsc` crate.

use proc_macro::TokenStream;
use quote::{quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{
    parse_macro_input, Data, DeriveInput, Error, Expr, ExprLit, FnArg, ItemFn, Lit, Meta, Pat,
    ReturnType, Type,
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
/// The type follows serde's attributes. Those of the crate ts-rs, such as
/// `#[ts(optional)]`, work as well.
#[proc_macro_attribute]
pub fn typescript(options: TokenStream, item: TokenStream) -> TokenStream {
    if !options.is_empty() {
        let options = proc_macro2::TokenStream::from(options);
        let error = Error::new(options.span(), "#[typescript] takes no options");
        return error.into_compile_error().into();
    }
    let item = proc_macro2::TokenStream::from(item);
    quote! {
        #[derive(::inertia_rsc::ts_rs::TS)]
        #[ts(crate = "::inertia_rsc::ts_rs")]
        #item
    }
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
///   gets the same result.
/// - Props with `children`, or another field of type `Node`, have `#[derive(CacheProps)]`
///   instead. That content is passed through: it is not cached, nor part of the key.
/// - The function may run after the response. It is an `async fn` that returns a
///   `laravel::Result`. A failure is not kept.
/// - The first visitor waits for the whole component, with its slow parts, so put a
///   `<Suspense>` around it.
/// - It takes the tags of everything cached that it uses, and without a `cache_life` of its
///   own also the shortest time.
#[proc_macro_attribute]
pub fn use_cache(options: TokenStream, item: TokenStream) -> TokenStream {
    let options = proc_macro2::TokenStream::from(options);
    let function = parse_macro_input!(item as ItemFn);
    expand_cached(options, function)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn expand_cached(
    options: proc_macro2::TokenStream,
    mut function: ItemFn,
) -> syn::Result<proc_macro2::TokenStream> {
    if !options.is_empty() {
        let message = "#[use_cache] takes no options: call `cache_life(...)` and `cache_tag(...)` in the function";
        return Err(Error::new(options.span(), message));
    }
    let signature = function.sig.clone();
    if signature.asyncness.is_none() {
        let message = "a cached function is an `async fn`, as in Next.js";
        return Err(Error::new(signature.fn_token.span, message));
    }
    if !signature.generics.params.is_empty() {
        let message = "a cached function cannot be generic, and owns its arguments";
        return Err(Error::new(signature.generics.span(), message));
    }
    let ReturnType::Type(_, output) = &signature.output else {
        let message = "a cached function returns a `laravel::Result<...>`";
        return Err(Error::new(signature.span(), message));
    };
    let mut names = Vec::new();
    let mut types = Vec::new();
    let mut calls = Vec::new();
    for (at, argument) in signature.inputs.iter().enumerate() {
        let FnArg::Typed(argument) = argument else {
            return Err(Error::new(
                argument.span(),
                "a cached function is not a method",
            ));
        };
        if let Type::Reference(reference) = &*argument.ty {
            if reference
                .lifetime
                .as_ref()
                .is_none_or(|life| life.ident != "static")
            {
                let message = "a cached function may run after the response, so it owns its arguments: take a `String` and not a `&str`";
                return Err(Error::new(reference.span(), message));
            }
        }
        names.push(quote::format_ident!("argument{at}"));
        types.push(&argument.ty);
        // An error about the type is then shown at the argument.
        let name = names.last();
        calls.push(quote_spanned!(argument.ty.span()=> .argument(&mut #name)));
    }
    let name = &signature.ident;
    let visibility = std::mem::replace(&mut function.vis, syn::Visibility::Inherited);
    // Documentation, `#[allow]` and the like are for the function that others see.
    let attributes = std::mem::take(&mut function.attrs);
    let make = quote::format_ident!("make");
    function.sig.ident = make.clone();
    Ok(quote! {
        #(#attributes)*
        #visibility async fn #name(#(mut #names: #types),*) -> #output {
            #function
            ::inertia_rsc::CacheCall::new(&#make, concat!(line!(), ":", column!()))
                #(#calls)*
                .run(move || #make(#(#names),*))
                .await
        }
    })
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
