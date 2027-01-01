//! `#[page_query("/films/{film}")]`.

use proc_macro2::{TokenStream, TokenTree};
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::parse::Parser;
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Error, Fields, Ident, LitStr, Meta, Result, Type};

pub fn expand(path: &LitStr, item: &DeriveInput) -> Result<TokenStream> {
    if !item.generics.params.is_empty() {
        return Err(Error::new(
            item.generics.span(),
            "#[page_query] takes no generics and no lifetimes: the address is read into it",
        ));
    }
    if let Some(attribute) = item.attrs.iter().find(|attribute| is_default(attribute)) {
        return Err(Error::new(
            attribute.span(),
            "give each field its own `#[default]`: this would read the default from the default",
        ));
    }
    let named = match &item.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => Some(&fields.named),
            _ => None,
        },
        _ => None,
    };
    let Some(fields) = named else {
        return Err(Error::new(
            item.ident.span(),
            "#[page_query] is for a struct with named fields",
        ));
    };
    refuse_two_names(&item.attrs, true)?;
    for field in fields {
        refuse_two_names(&field.attrs, false)?;
        if !has_fallback(&field.attrs, &field.ty) {
            return Err(Error::new(
                field.span(),
                "an address can lack this. Add `#[default]` or `#[default = ...]`, or make it an `Option`",
            ));
        }
    }
    let mut item = item.clone();
    without_last_commas(&mut item);
    let parameters = parameters(path)?;
    let (name, visibility) = (&item.ident, &item.vis);
    let text = name.to_string();
    let doc = format!(
        "The address of `{}` with this query. What is equal to the default is left out.",
        path.value()
    );
    Ok(quote! {
        #[::laravel::query]
        #[derive(::inertia_rsc::serde::Serialize, ::inertia_rsc::ts_rs::TS)]
        #[ts(crate = "::inertia_rsc::ts_rs")]
        #item

        /// What Laravel reads from an address without a query.
        impl ::core::default::Default for #name {
            fn default() -> Self {
                ::inertia_rsc::empty_query()
            }
        }

        impl #name {
            #[doc = #doc]
            #[must_use]
            #visibility fn href(&self, #(#parameters: impl ::core::fmt::Display),*) -> ::std::string::String {
                ::inertia_rsc::page_address(#path, &[#(&#parameters),*], self)
            }
        }

        ::inertia_rsc::inventory::submit! {
            ::inertia_rsc::PageQuery {
                path: #path,
                typed: |types| types.name::<#name>(),
                try_it: ::inertia_rsc::try_query::<#name>,
                in_test: ::core::cfg!(test),
                module: ::core::module_path!(),
                name: #text,
            }
        }
    })
}

/// The names in `/films/{film}/reviews/{review}`.
fn parameters(path: &LitStr) -> Result<Vec<Ident>> {
    let text = path.value();
    let error = |message: &str| Err(Error::new(path.span(), message));
    if !text.starts_with('/') {
        return error("the path of a route, which starts with `/`");
    }
    let mut names = Vec::new();
    let mut rest = text.as_str();
    while let Some((_, after)) = rest.split_once('{') {
        let Some((name, after)) = after.split_once('}') else {
            return error("this `{` is never closed");
        };
        // `{post:slug}` is a `post`, found by its slug.
        let name = name.split_once(':').map_or(name, |(name, _)| name);
        let Ok(name) = Ident::parse_any.parse_str(name) else {
            return error(
                "only parameters such as `{film}` and `{post:slug}`: no `{film?}` and no `{*path}`",
            );
        };
        if ["self", "Self", "super", "crate", "_"]
            .iter()
            .any(|word| name == word)
        {
            return error("Rust cannot have an argument with the name of this parameter");
        }
        names.push(format_ident!("r#{name}"));
        rest = after;
    }
    Ok(names)
}

fn has_fallback(attributes: &[syn::Attribute], ty: &Type) -> bool {
    let Type::Path(path) = ty else {
        return attributes.iter().any(is_default);
    };
    let last = path.path.segments.last();
    attributes.iter().any(is_default) || last.is_some_and(|last| last.ident == "Option")
}

/// `#[default]`, `#[default = 1]` and `#[serde(default)]`.
fn is_default(attribute: &syn::Attribute) -> bool {
    if attribute.path().is_ident("default") {
        return true;
    }
    options(attribute, "serde")
        .iter()
        .any(|(name, _)| name == "default")
}

/// As in `#[serde(rename = "p",)]`, which rustfmt writes when it breaks a line: ts-rs forgets the whole attribute then.
fn without_last_commas(item: &mut DeriveInput) {
    let Data::Struct(data) = &mut item.data else {
        return;
    };
    let of_fields = data.fields.iter_mut().flat_map(|field| &mut field.attrs);
    for attribute in item.attrs.iter_mut().chain(of_fields) {
        let Meta::List(list) = &mut attribute.meta else {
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

/// A field has one name, in the address and in TypeScript. ts-rs does not read `rename(...)`, and Laravel no `#[ts(...)]`.
fn refuse_two_names(attributes: &[syn::Attribute], of_the_struct: bool) -> Result<()> {
    for attribute in attributes {
        for (name, _) in options(attribute, "ts") {
            // `#[ts(rename = "...")]` above a struct is the name of its type.
            if name == "rename_all" || (name == "rename" && !of_the_struct) {
                return Err(Error::new(
                    name.span(),
                    "Laravel does not see this name: use `#[serde(...)]`, which TypeScript follows",
                ));
            }
        }
        let serde = options(attribute, "serde");
        for (name, is_list) in serde {
            if is_list && name == "bound" {
                // ts-rs cannot read it, and forgets the whole attribute.
                return Err(Error::new(
                    name.span(),
                    "a struct without generics needs no `bound(...)`",
                ));
            }
            if is_list && (name == "rename" || name == "rename_all") {
                return Err(Error::new(
                    name.span(),
                    "a field has one name in the address: write `rename = \"...\"` or `rename_all = \"...\"`",
                ));
            }
        }
    }
    Ok(())
}

/// The names of the options, and whether each is a list, as in `name(...)`. Not read as `Meta`: that refuses `#[ts(type = "...")]`.
fn options(attribute: &syn::Attribute, of: &str) -> Vec<(Ident, bool)> {
    let Meta::List(list) = &attribute.meta else {
        return Vec::new();
    };
    if !list.path.is_ident(of) {
        return Vec::new();
    }
    let mut options = Vec::new();
    let mut is_start = true;
    let mut tokens = list.tokens.clone().into_iter().peekable();
    while let Some(token) = tokens.next() {
        if let (true, TokenTree::Ident(name)) = (is_start, &token) {
            let is_list = matches!(tokens.peek(), Some(TokenTree::Group(_)));
            options.push((name.clone(), is_list));
        }
        is_start = matches!(&token, TokenTree::Punct(punct) if punct.as_char() == ',');
    }
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cannot_be_in_an_address_is_refused() {
        let refused = |path: &str, item: TokenStream| {
            let path = LitStr::new(path, proc_macro2::Span::call_site());
            let result = expand(&path, &syn::parse2(item).unwrap());
            result.err().map(|error| error.to_string())
        };
        let good = quote!(
            struct Search {
                #[default]
                q: String,
                #[serde(default)]
                page: u32,
                sort: Option<Sort>,
            }
        );
        for (path, item, message) in [
            ("films", good.clone(), "starts with `/`"),
            ("/films/{film", good.clone(), "never closed"),
            ("/films/{film?}", good.clone(), "only parameters such as"),
            ("/docs/{*path}", good.clone(), "only parameters such as"),
            (
                "/",
                quote!(
                    struct Search {
                        q: String,
                    }
                ),
                "an address can lack this",
            ),
            (
                "/",
                quote!(
                    struct Search<'a> {
                        q: Option<&'a str>,
                    }
                ),
                "no lifetimes",
            ),
            (
                "/",
                quote!(
                    struct Search(Option<u32>);
                ),
                "named fields",
            ),
            (
                "/",
                quote!(
                    enum Search {
                        A,
                    }
                ),
                "named fields",
            ),
        ] {
            let error = refused(path, item).unwrap_or_else(|| panic!("{path}: no \"{message}\""));
            assert!(error.contains(message), "{error}");
        }
        assert_eq!(
            refused("/films/{film}/reviews/{review}", good.clone()),
            None
        );
        assert_eq!(refused("/{type}/{post:slug}", good), None);
        for (path, item, message) in [
            (
                "/",
                quote!(
                    #[serde(default)]
                    struct Search {
                        q: Option<u32>,
                    }
                ),
                "its own `#[default]`",
            ),
            (
                "/",
                quote!(
                    #[serde(rename_all(serialize = "camelCase"), default)]
                    struct Search {
                        q: Option<u32>,
                    }
                ),
                "its own `#[default]`",
            ),
            (
                "/{self}",
                quote!(
                    struct Search {
                        q: Option<u32>,
                    }
                ),
                "Rust cannot have",
            ),
        ] {
            let error = refused(path, item).unwrap_or_else(|| panic!("{path}: no \"{message}\""));
            assert!(error.contains(message), "{error}");
        }
        let named = |name: TokenStream| {
            quote!(
                struct Search {
                    #[serde(#name, default)]
                    page: u32,
                }
            )
        };
        assert_eq!(refused("/", named(quote!(rename = "p"))), None);
        let error = refused(
            "/",
            named(quote!(rename(serialize = "p", deserialize = "p"))),
        );
        assert!(error.unwrap().contains("one name in the address"));
        for (above, on_field, message) in [
            (
                quote!(#[serde(rename_all(serialize = "camelCase"))]),
                quote!(),
                "one name in the address",
            ),
            (
                quote!(#[serde(rename_all = "camelCase", bound(deserialize = ""))]),
                quote!(),
                "needs no `bound(...)`",
            ),
            (
                quote!(#[ts(rename_all = "camelCase")]),
                quote!(),
                "does not see this name",
            ),
            (
                quote!(),
                quote!(#[ts(rename = "p")]),
                "does not see this name",
            ),
            (
                quote!(),
                quote!(#[ts(type = "number", rename = "p")]),
                "does not see this name",
            ),
            (
                quote!(),
                quote!(#[ts(as = "Option<u32>", rename = "p")]),
                "does not see this name",
            ),
        ] {
            let error = refused(
                "/",
                quote!(#above struct Search { #on_field page: Option<u32> }),
            );
            assert!(error.unwrap().contains(message));
        }
        let named = quote!(
            #[ts(rename = "Films")]
            #[serde(rename_all = "camelCase")]
            struct Search {
                page: Option<u32>,
            }
        );
        assert_eq!(refused("/", named), None);
    }
}
