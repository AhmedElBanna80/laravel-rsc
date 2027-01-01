//! `#[page_query("/films/{film}")]`.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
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
    refuse_two_names(&item.attrs)?;
    for field in fields {
        refuse_two_names(&field.attrs)?;
        if !has_fallback(&field.attrs, &field.ty) {
            return Err(Error::new(
                field.span(),
                "an address can lack this. Add `#[default]` or `#[default = ...]`, or make it an `Option`",
            ));
        }
    }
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
    serde_options(attribute)
        .iter()
        .any(|option| option.path().is_ident("default"))
}

/// A field has one name, in the address and in TypeScript. ts-rs does not read `rename(...)`.
fn refuse_two_names(attributes: &[syn::Attribute]) -> Result<()> {
    let options = attributes.iter().flat_map(serde_options);
    for option in options.filter(|option| matches!(option, Meta::List(_))) {
        if option.path().is_ident("rename") || option.path().is_ident("rename_all") {
            return Err(Error::new(
                option.span(),
                "a field has one name in the address: write `rename = \"...\"` or `rename_all = \"...\"`",
            ));
        }
    }
    Ok(())
}

fn serde_options(attribute: &syn::Attribute) -> Vec<Meta> {
    if !attribute.path().is_ident("serde") {
        return Vec::new();
    }
    let options = Punctuated::<Meta, syn::Token![,]>::parse_terminated;
    let options = attribute.parse_args_with(options).unwrap_or_default();
    options.into_iter().collect()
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
    }
}
