//! What a struct or enum looks like in JSON, for `crates/inertia-rsc/src/shapes.rs`. It follows
//! serde's attributes. With one that is not known here, nothing is compared.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::meta::ParseNestedMeta;
use syn::{
    Attribute, Data, DeriveInput, Expr, Fields, FieldsNamed, Ident, LitStr, Result, Token, Variant,
};

/// The implementations of `Described`: one for each depth, because types can contain each other.
pub fn of(item: &DeriveInput) -> TokenStream {
    let depths: Vec<_> = (0..=6).map(|depth| format_ident!("Depth{depth}")).collect();
    let shape = known(item).unwrap_or_else(|| quote!(::inertia_rsc::shapes::Shape::Any));
    let name = &item.ident;
    let (generics, arguments, bounds) = item.generics.split_for_impl();
    let of_depth = |depth: &Ident, shape: &TokenStream| {
        quote! {
            #[automatically_derived]
            #[allow(clippy::all, clippy::pedantic)]
            impl #generics ::inertia_rsc::shapes::Described<::inertia_rsc::shapes::#depth> for #name #arguments #bounds {
                const SHAPE: ::inertia_rsc::shapes::Shape = {
                    // Nothing else is imported: the app may have a type with that name.
                    #[allow(unused_imports)]
                    use ::inertia_rsc::shapes::Unknown as _;
                    #shape
                };
            }
        }
    };
    let deepest = of_depth(&depths[0], &quote!(::inertia_rsc::shapes::Shape::Any));
    let others = depths.windows(2).map(|pair| {
        let inside = &pair[0];
        of_depth(
            &pair[1],
            &quote! {
                #[allow(dead_code)]
                type __Inside = ::inertia_rsc::shapes::#inside;
                #shape
            },
        )
    });
    quote!(#deepest #(#others)*)
}

/// An enum without data as the prop of a client component. Nothing when a name of it is not known for sure.
pub fn prop(item: &DeriveInput) -> Option<TokenStream> {
    let Data::Enum(data) = &item.data else {
        return None;
    };
    let container = Options::read(&item.attrs)?;
    if container.skip || container.other || container.optional || data.variants.is_empty() {
        return None;
    }
    let ident = &item.ident;
    let (mut names, mut arms) = (Vec::new(), Vec::new());
    for variant in &data.variants {
        let mut options = Options::read(&variant.attrs)?;
        if options.skip || options.other {
            return None;
        }
        options.default = false; // An `alias` counts only when it is read.
        let name = name_of(variant, options, &container)?;
        let (variant, conditions) = (&variant.ident, conditions(&variant.attrs));
        names.push(quote!(#(#conditions)* #name));
        arms.push(quote!(#(#conditions)* #ident::#variant => #name));
    }
    let (generics, arguments, bounds) = item.generics.split_for_impl();
    let implementations = [(quote!(), quote!(self)), (quote!(&), quote!(*self))].map(|(reference, value)| {
        quote! {
            #[automatically_derived]
            #[allow(deprecated, unreachable_code)] // `cfg` can take every name away.
            impl #generics ::inertia_rsc::props::Accepts<::inertia_rsc::props::ts::string> for #reference #ident #arguments #bounds {
                const TEXTS: &'static [&'static str] = &[#(#names),*];
                fn into_value(self) -> ::inertia_rsc::rust_rsc::Value {
                    let name: &'static str = match #value { #(#arms),* };
                    ::inertia_rsc::rust_rsc::Value::from(name)
                }
            }
        }
    });
    Some(quote!(#(#implementations)*))
}

/// The text for a variant without data.
fn name_of(variant: &Variant, options: Options, container: &Options) -> Option<String> {
    if !matches!(variant.fields, Fields::Unit) || options.default || options.optional {
        return None;
    }
    let ident = variant.ident.to_string();
    let name = || container.case.variant(ident.trim_start_matches("r#"));
    Some(options.name.unwrap_or_else(name))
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
                let fields = named(fields, &container)?;
                Some(quote!(::inertia_rsc::shapes::Shape::Object(#text, &[#(#fields),*])))
            }
            // `struct Id(u32)` is a number.
            Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
                let field = &fields.unnamed[0];
                let plain = Options::read(&field.attrs)? == Options::default();
                plain.then(|| probe(&field.ty))
            }
            _ => None,
        },
        Data::Enum(data) => {
            let mut names = Vec::new();
            for variant in &data.variants {
                let options = Options::read(&variant.attrs)?;
                let skip = options.skip;
                let name = name_of(variant, options, &container)?;
                if !skip {
                    let conditions = conditions(&variant.attrs);
                    names.push(quote!(#(#conditions)* #name));
                }
            }
            Some(quote!(::inertia_rsc::shapes::Shape::Strings(&[#(#names),*])))
        }
        Data::Union(_) => None,
    }
}

fn named(fields: &FieldsNamed, container: &Options) -> Option<Vec<TokenStream>> {
    let mut found = Vec::new();
    for field in &fields.named {
        let options = Options::read(&field.attrs)?;
        if options.skip {
            continue;
        }
        let ident = field.ident.as_ref()?.to_string();
        let ident = ident.trim_start_matches("r#");
        let name = options.name.unwrap_or_else(|| container.case.field(ident));
        let shape = match options.other {
            true => quote!(::inertia_rsc::shapes::Shape::Any),
            false => probe(&field.ty),
        };
        let needed = !(options.default || container.default);
        let always = !options.optional;
        let conditions = conditions(&field.attrs);
        found.push(quote!(#(#conditions)* ::inertia_rsc::shapes::Field { name: #name, shape: #shape, needed: #needed, always: #always }));
    }
    Some(found)
}

fn probe(ty: &syn::Type) -> TokenStream {
    quote!(<::inertia_rsc::shapes::Probe<#ty, __Inside>>::SHAPE)
}

/// `#[cfg(...)]`, which the compiler has not applied yet.
fn conditions(attributes: &[Attribute]) -> Vec<&Attribute> {
    let conditions = attributes.iter().filter(|a| a.path().is_ident("cfg"));
    conditions.collect()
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
            } else if attribute.path().is_ident("cfg_attr") {
                return None; // It may hold one of serde's.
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
            "type" | "as" => {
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
