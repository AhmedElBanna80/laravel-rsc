//! What a struct or enum looks like in JSON, for `crates/inertia-rsc/src/shapes.rs`. It follows
//! serde's attributes. With one that is not known here, nothing is compared.

use proc_macro2::TokenStream;
use quote::{quote, ToTokens};
use syn::meta::ParseNestedMeta;
use syn::{Attribute, Data, DeriveInput, Expr, Fields, FieldsNamed, Ident, LitStr, Result, Token};

/// The implementation of `Described`.
pub fn of(item: &DeriveInput) -> TokenStream {
    let shape = known(item).unwrap_or_else(|| quote!(Shape::Any));
    let name = &item.ident;
    let (generics, arguments, bounds) = item.generics.split_for_impl();
    quote! {
        #[automatically_derived]
        #[allow(clippy::all, clippy::pedantic)]
        impl #generics ::inertia_rsc::shapes::Described for #name #arguments #bounds {
            const SHAPE: ::inertia_rsc::shapes::Shape = {
                #[allow(unused_imports)]
                use ::inertia_rsc::shapes::{Field, Probe, Shape, Unknown as _};
                #shape
            };
        }
    }
}

fn known(item: &DeriveInput) -> Option<TokenStream> {
    let container = Options::read(&item.attrs)?;
    if container.skip || container.other || container.optional {
        return None;
    }
    let text = item.ident.to_string();
    match &item.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => {
                let fields = named(fields, &container, &item.ident)?;
                Some(quote!(Shape::Object(#text, &[#(#fields),*])))
            }
            // `struct Id(u32)` is a number.
            Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
                let field = &fields.unnamed[0];
                let plain = Options::read(&field.attrs)? == Options::default();
                (plain && !mentions(&field.ty, &item.ident)).then(|| probe(&field.ty))
            }
            _ => None,
        },
        Data::Enum(data) => {
            let mut names = Vec::new();
            for variant in &data.variants {
                let options = Options::read(&variant.attrs)?;
                if !matches!(variant.fields, Fields::Unit) || options.default || options.optional {
                    return None;
                }
                if !options.skip {
                    let name = variant.ident.to_string();
                    names.push(
                        options
                            .name
                            .unwrap_or_else(|| container.case.variant(&name)),
                    );
                }
            }
            Some(quote!(Shape::Strings(&[#(#names),*])))
        }
        Data::Union(_) => None,
    }
}

fn named(fields: &FieldsNamed, container: &Options, own: &Ident) -> Option<Vec<TokenStream>> {
    let mut found = Vec::new();
    for field in &fields.named {
        let options = Options::read(&field.attrs)?;
        if options.skip {
            continue;
        }
        let ident = field.ident.as_ref()?.to_string();
        let ident = ident.trim_start_matches("r#");
        let name = options.name.unwrap_or_else(|| container.case.field(ident));
        // A type that contains itself has no end.
        let shape = match options.other || mentions(&field.ty, own) {
            true => quote!(Shape::Any),
            false => probe(&field.ty),
        };
        let needed = !(options.default || container.default);
        let always = !options.optional;
        found.push(quote!(Field { name: #name, shape: #shape, needed: #needed, always: #always }));
    }
    Some(found)
}

fn probe(ty: &syn::Type) -> TokenStream {
    quote!(<Probe<#ty>>::SHAPE)
}

fn mentions(ty: &syn::Type, name: &Ident) -> bool {
    fn inside(tokens: TokenStream, name: &Ident) -> bool {
        tokens.into_iter().any(|token| match token {
            proc_macro2::TokenTree::Ident(ident) => ident == *name || ident == "Self",
            proc_macro2::TokenTree::Group(group) => inside(group.stream(), name),
            _ => false,
        })
    }
    inside(ty.to_token_stream(), name)
}

/// What serde's attributes say, of the type, a field or a variant.
#[derive(Default, PartialEq)]
struct Options {
    name: Option<String>,
    case: Case,
    /// Reading works without it.
    default: bool,
    /// It is not always written.
    optional: bool,
    /// It is neither read nor written.
    skip: bool,
    /// It is read or written by a function of the app.
    other: bool,
}

impl Options {
    /// `None` with an attribute that is not known here.
    fn read(attributes: &[Attribute]) -> Option<Self> {
        let mut options = Self::default();
        for attribute in attributes {
            let result = if attribute.path().is_ident("serde") {
                attribute.parse_nested_meta(|meta| options.serde(&meta))
            } else if attribute.path().is_ident("ts") {
                attribute.parse_nested_meta(|meta| options.ts(&meta))
            } else {
                Ok(())
            };
            result.ok()?;
        }
        Some(options)
    }

    fn serde(&mut self, meta: &ParseNestedMeta) -> Result<()> {
        let name = meta.path.require_ident()?.to_string();
        match name.as_str() {
            // `rename(serialize = "…")` is not a text, so it ends here with an error.
            "rename" => self.name = Some(meta.value()?.parse::<LitStr>()?.value()),
            "rename_all" => {
                let case = meta.value()?.parse::<LitStr>()?.value();
                self.case = Case::named(&case).ok_or_else(|| meta.error("not known"))?;
            }
            "default" => {
                self.default = true;
                value(meta)?;
            }
            // It can also have another name.
            "alias" => {
                self.default = true;
                value(meta)?;
            }
            "skip" => self.skip = true,
            "skip_serializing" => self.optional = true,
            "skip_serializing_if" => {
                self.optional = true;
                value(meta)?;
            }
            "skip_deserializing" => {
                self.default = true;
                self.other = true;
            }
            "with" | "serialize_with" | "deserialize_with" => {
                self.other = true;
                value(meta)?;
            }
            "deny_unknown_fields" => {}
            "bound" | "crate" | "borrow" | "expecting" => value(meta)?,
            _ => return Err(meta.error("not known")),
        }
        Ok(())
    }

    fn ts(&mut self, meta: &ParseNestedMeta) -> Result<()> {
        let name = meta.path.require_ident()?.to_string();
        match name.as_str() {
            // TypeScript is told something else than what is sent.
            "optional" => {
                self.other = true;
                value(meta)
            }
            "inline" | "export" | "export_to" | "crate" => value(meta),
            _ => Err(meta.error("not known")),
        }
    }
}

/// Reads over `= …`, if it is there.
fn value(meta: &ParseNestedMeta) -> Result<()> {
    if meta.input.peek(Token![=]) {
        meta.value()?.parse::<Expr>()?;
    }
    Ok(())
}

/// The value of `rename_all`.
#[derive(Default, Clone, Copy, PartialEq)]
enum Case {
    #[default]
    AsItIs,
    Lower,
    Upper,
    Pascal,
    Camel,
    Snake,
    ScreamingSnake,
    Kebab,
    ScreamingKebab,
}

impl Case {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "lowercase" => Self::Lower,
            "UPPERCASE" => Self::Upper,
            "PascalCase" => Self::Pascal,
            "camelCase" => Self::Camel,
            "snake_case" => Self::Snake,
            "SCREAMING_SNAKE_CASE" => Self::ScreamingSnake,
            "kebab-case" => Self::Kebab,
            "SCREAMING-KEBAB-CASE" => Self::ScreamingKebab,
            _ => return None,
        })
    }

    /// Of a field, which Rust writes as `max_price`. As serde does it.
    fn field(self, name: &str) -> String {
        let pascal = || {
            let mut after = true;
            let mut text = String::new();
            for letter in name.chars() {
                if letter == '_' {
                    after = true;
                } else if std::mem::take(&mut after) {
                    text.push(letter.to_ascii_uppercase());
                } else {
                    text.push(letter);
                }
            }
            text
        };
        match self {
            Self::AsItIs | Self::Lower | Self::Snake => name.to_owned(),
            Self::Upper | Self::ScreamingSnake => name.to_ascii_uppercase(),
            Self::Pascal => pascal(),
            Self::Camel => first_small(&pascal()),
            Self::Kebab => name.replace('_', "-"),
            Self::ScreamingKebab => name.to_ascii_uppercase().replace('_', "-"),
        }
    }

    /// Of a variant, which Rust writes as `MaxPrice`.
    fn variant(self, name: &str) -> String {
        let snake = || {
            let mut text = String::new();
            for (at, letter) in name.char_indices() {
                if at > 0 && letter.is_uppercase() {
                    text.push('_');
                }
                text.push(letter.to_ascii_lowercase());
            }
            text
        };
        match self {
            Self::AsItIs | Self::Pascal => name.to_owned(),
            Self::Lower => name.to_ascii_lowercase(),
            Self::Upper => name.to_ascii_uppercase(),
            Self::Camel => first_small(name),
            Self::Snake => snake(),
            Self::ScreamingSnake => snake().to_ascii_uppercase(),
            Self::Kebab => snake().replace('_', "-"),
            Self::ScreamingKebab => snake().to_ascii_uppercase().replace('_', "-"),
        }
    }
}

fn first_small(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_ascii_lowercase().to_string() + letters.as_str()
    })
}
