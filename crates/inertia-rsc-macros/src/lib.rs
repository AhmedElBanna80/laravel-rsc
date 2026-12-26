//! The `#[action]` and `#[typescript]` attributes. Use it through the `inertia-rsc` crate.

use proc_macro::TokenStream;
use quote::quote;
use syn::spanned::Spanned;
use syn::{parse_macro_input, Error, Expr, ExprLit, FnArg, ItemFn, Lit, Meta, Pat, ReturnType};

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
