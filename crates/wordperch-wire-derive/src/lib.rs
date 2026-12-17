//! The `Wire` derive: the JSON Schema of a WordPerch wire type, read from its fields and serde attributes.
//!
//! The generated `wordperch_api::wire::Wire` implementation describes exactly what serde puts on the wire:
//! field names after `rename`/`rename_all`, `deny_unknown_fields` as `additionalProperties: false`, and
//! `Option` as a nullable value. Doc comments become descriptions. `#[wire(...)]` adds what serde can't
//! say: constraints, formats, defaults and which fields may be left out.
//!
//! ```ignore
//! /// A reader's display name.
//! #[derive(Serialize, Deserialize, Wire)]
//! #[serde(rename_all = "camelCase", deny_unknown_fields)]
//! struct Rename {
//!     #[wire(min_length = 1, max_length = 80)]
//!     display_name: String,
//!     #[wire(optional, format = "uuid")]
//!     reader_id: Option<String>,
//! }
//! ```
//!
//! On a type: `inline` (no component, the schema appears where the type is used), `name = "..."`,
//! `schema = "<json>"` (the whole schema, for shapes the derive does not model), `min_properties = n`.
//! On a field: `optional` (not in `required`), `nullable` (with `optional`: may also be null),
//! `schema = "<json>"`, `format`, `pattern`, `min_length`, `max_length`, `minimum`, `maximum`,
//! `exclusive_minimum`, `min_items`, `max_items`, `default = "<json>"`, `constant = "..."`, `read_only`,
//! `write_only`, `deprecated`.

use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens};
use quote::quote;
use syn::spanned::Spanned;
use syn::{Attribute, Data, DeriveInput, Expr, ExprLit, Fields, Lit, LitStr, Meta, Type, parse_macro_input};

/// Derives `wordperch_api::wire::Wire`. See the crate documentation for the attributes.
#[proc_macro_derive(Wire, attributes(wire))]
pub fn derive_wire(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(&input).unwrap_or_else(syn::Error::into_compile_error).into()
}

#[derive(Default)]
struct TypeOptions {
    inline: bool,
    name: Option<String>,
    schema: Option<LitStr>,
    min_properties: Option<Expr>,
    rename_all: Option<String>,
    closed: bool,
    transparent: bool,
}

#[derive(Default)]
#[allow(clippy::struct_excessive_bools, reason = "one flag per attribute")]
struct FieldOptions {
    optional: bool,
    nullable: bool,
    schema: Option<LitStr>,
    // Keywords copied onto the property's schema, in this order.
    keywords: Vec<(&'static str, Tokens)>,
    rename: Option<String>,
    skip: bool,
    flatten: bool,
}

fn expand(input: &DeriveInput) -> syn::Result<Tokens> {
    let options = type_options(&input.attrs)?;
    let ident = &input.ident;
    let name = options.name.clone().unwrap_or_else(|| ident.to_string());
    let description = doc(&input.attrs);
    let body =
        if let Some(schema) = &options.schema {
            quote! { ::wordperch_api::wire::raw(#schema) }
        } else {
            match &input.data {
                Data::Struct(data) => struct_schema(&options, &data.fields, description.as_deref())?,
                Data::Enum(data) => {
                    let mut values = Vec::new();
                    for variant in &data.variants {
                        if !matches!(variant.fields, Fields::Unit) {
                            return Err(syn::Error::new(
                                variant.span(),
                                "Wire derives only string enums; give other enums #[wire(schema = \"...\")]",
                            ));
                        }
                        let renamed = serde_rename(&variant.attrs)?;
                        values.push(renamed.unwrap_or_else(|| {
                            rename_variant(&variant.ident.to_string(), options.rename_all.as_deref())
                        }));
                    }
                    let description = description.iter();
                    quote! {{
                        let mut schema = ::wordperch_api::wire::Object::new();
                        schema.insert("type".into(), "string".into());
                        #( schema.insert("description".into(), #description.into()); )*
                        schema.insert("enum".into(), ::wordperch_api::wire::Value::Array(
                            vec![#( ::wordperch_api::wire::Value::from(#values) ),*]));
                        ::wordperch_api::wire::Value::Object(schema)
                    }}
                }
                Data::Union(_) => return Err(syn::Error::new(input.span(), "Wire does not support unions")),
            }
        };
    let reference = if options.inline {
        quote! { #body }
    } else {
        quote! { registry.named(#name, |registry| { let _ = &registry; #body }) }
    };
    let (generics, type_generics, where_clause) = input.generics.split_for_impl();
    Ok(quote! {
        impl #generics ::wordperch_api::wire::Wire for #ident #type_generics #where_clause {
            fn reference(registry: &mut ::wordperch_api::wire::Registry) -> ::wordperch_api::wire::Value {
                let _ = &registry;
                #reference
            }
        }
    })
}

fn struct_schema(options: &TypeOptions, fields: &Fields, description: Option<&str>) -> syn::Result<Tokens> {
    if options.transparent {
        let field = fields
            .iter()
            .next()
            .ok_or_else(|| syn::Error::new(Span::call_site(), "a transparent type needs a field"))?;
        let ty = &field.ty;
        return Ok(quote! { <#ty as ::wordperch_api::wire::Wire>::reference(registry) });
    }
    let Fields::Named(named) = fields else {
        return Err(syn::Error::new(
            fields.span(),
            "Wire derives structs with named fields; give others #[wire(schema = \"...\")]",
        ));
    };
    let mut properties = Vec::new();
    let mut required = Vec::new();
    for field in &named.named {
        let field_options = field_options(&field.attrs)?;
        if field_options.skip {
            continue;
        }
        if field_options.flatten {
            return Err(syn::Error::new(
                field.span(),
                "Wire can't describe #[serde(flatten)]; give the type #[wire(schema = \"...\")]",
            ));
        }
        let ident = field.ident.as_ref().map_or_default(ToString::to_string);
        let ident = ident.strip_prefix("r#").unwrap_or(&ident).to_owned();
        let wire_name = field_options
            .rename
            .clone()
            .unwrap_or_else(|| rename_field(&ident, options.rename_all.as_deref()));
        let option_inner = option_inner(&field.ty);
        let schema = if let Some(schema) = &field_options.schema {
            quote! { ::wordperch_api::wire::raw(#schema) }
        } else {
            match option_inner {
                Some(inner) if field_options.optional && !field_options.nullable => {
                    quote! { <#inner as ::wordperch_api::wire::Wire>::reference(registry) }
                }
                _ => {
                    let ty = &field.ty;
                    quote! { <#ty as ::wordperch_api::wire::Wire>::reference(registry) }
                }
            }
        };
        if !field_options.optional {
            required.push(wire_name.clone());
        }
        let keys = field_options.keywords.iter().map(|(key, _)| *key);
        let values = field_options.keywords.iter().map(|(_, value)| value);
        let field_description = doc(&field.attrs).into_iter();
        properties.push(quote! {{
            let mut property = #schema;
            #( ::wordperch_api::wire::annotate(&mut property, "description", #field_description.into()); )*
            #( ::wordperch_api::wire::annotate(&mut property, #keys, ::wordperch_api::wire::Value::from(#values)); )*
            properties.insert(#wire_name.into(), property);
        }});
    }
    let closed = options.closed;
    let min_properties = options.min_properties.iter();
    let description = description.into_iter();
    let required = if required.is_empty() {
        quote! {}
    } else {
        quote! {
            schema.insert("required".into(), ::wordperch_api::wire::Value::Array(
                vec![#( ::wordperch_api::wire::Value::from(#required) ),*]));
        }
    };
    Ok(quote! {{
        let mut schema = ::wordperch_api::wire::Object::new();
        schema.insert("type".into(), "object".into());
        if #closed {
            schema.insert("additionalProperties".into(), false.into());
        }
        #( schema.insert("minProperties".into(), ::wordperch_api::wire::Value::from(#min_properties)); )*
        #( schema.insert("description".into(), #description.into()); )*
        #required
        let mut properties = ::wordperch_api::wire::Object::new();
        #( #properties )*
        schema.insert("properties".into(), ::wordperch_api::wire::Value::Object(properties));
        ::wordperch_api::wire::Value::Object(schema)
    }})
}

/// `Option<T>`'s `T`, read from the field's written type.
fn option_inner(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else { return None };
    let segment = path.path.segments.last()?;
    if segment.ident != "Option" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };
    match arguments.args.first()? {
        syn::GenericArgument::Type(inner) => Some(inner),
        _ => None,
    }
}

/// The doc comment, joined into one line the way the contract writes descriptions.
fn doc(attrs: &[Attribute]) -> Option<String> {
    let lines: Vec<String> = attrs
        .iter()
        .filter(|a| a.path().is_ident("doc"))
        .filter_map(|a| match &a.meta {
            Meta::NameValue(nv) => match &nv.value {
                Expr::Lit(ExprLit { lit: Lit::Str(s), .. }) => Some(s.value().trim().to_owned()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    let text = lines.join(" ").trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn type_options(attrs: &[Attribute]) -> syn::Result<TypeOptions> {
    let mut options = TypeOptions::default();
    for attr in attrs {
        if attr.path().is_ident("wire") {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("inline") {
                    options.inline = true;
                } else if meta.path.is_ident("name") {
                    options.name = Some(meta.value()?.parse::<LitStr>()?.value());
                } else if meta.path.is_ident("schema") {
                    options.schema = Some(meta.value()?.parse()?);
                } else if meta.path.is_ident("min_properties") {
                    options.min_properties = Some(meta.value()?.parse()?);
                } else {
                    return Err(meta.error("unknown wire option on a type"));
                }
                Ok(())
            })?;
        } else if attr.path().is_ident("serde") {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("rename_all") {
                    options.rename_all = Some(meta.value()?.parse::<LitStr>()?.value());
                } else if meta.path.is_ident("deny_unknown_fields") {
                    options.closed = true;
                } else if meta.path.is_ident("transparent") {
                    options.transparent = true;
                } else if meta.input.peek(syn::Token![=]) {
                    let _: Expr = meta.value()?.parse()?;
                } else if meta.input.peek(syn::token::Paren) {
                    let _: Tokens = meta.input.parse()?;
                }
                Ok(())
            })?;
        }
    }
    Ok(options)
}

fn field_options(attrs: &[Attribute]) -> syn::Result<FieldOptions> {
    let mut options = FieldOptions::default();
    for attr in attrs {
        if attr.path().is_ident("wire") {
            attr.parse_nested_meta(|meta| {
                let key = meta.path.get_ident().map_or_default(ToString::to_string);
                let keyword = match key.as_str() {
                    "optional" => {
                        options.optional = true;
                        return Ok(());
                    }
                    "nullable" => {
                        options.nullable = true;
                        return Ok(());
                    }
                    "schema" => {
                        options.schema = Some(meta.value()?.parse()?);
                        return Ok(());
                    }
                    "read_only" | "write_only" | "deprecated" => {
                        let name = match key.as_str() {
                            "read_only" => "readOnly",
                            "write_only" => "writeOnly",
                            _ => "deprecated",
                        };
                        options.keywords.push((name, quote! { true }));
                        return Ok(());
                    }
                    "default" => {
                        let json: LitStr = meta.value()?.parse()?;
                        options
                            .keywords
                            .push(("default", quote! { ::wordperch_api::wire::raw(#json) }));
                        return Ok(());
                    }
                    "format" => "format",
                    "pattern" => "pattern",
                    "constant" => "const",
                    "min_length" => "minLength",
                    "max_length" => "maxLength",
                    "minimum" => "minimum",
                    "maximum" => "maximum",
                    "exclusive_minimum" => "exclusiveMinimum",
                    "min_items" => "minItems",
                    "max_items" => "maxItems",
                    _ => return Err(meta.error("unknown wire option on a field")),
                };
                let value: Expr = meta.value()?.parse()?;
                options.keywords.push((keyword, quote! { #value }));
                Ok(())
            })?;
        } else if attr.path().is_ident("serde") {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("rename") {
                    options.rename = Some(meta.value()?.parse::<LitStr>()?.value());
                } else if meta.path.is_ident("skip") {
                    options.skip = true;
                } else if meta.path.is_ident("flatten") {
                    options.flatten = true;
                } else if meta.input.peek(syn::Token![=]) {
                    let _: Expr = meta.value()?.parse()?;
                } else if meta.input.peek(syn::token::Paren) {
                    let _: Tokens = meta.input.parse()?;
                }
                Ok(())
            })?;
        }
    }
    Ok(options)
}

fn serde_rename(attrs: &[Attribute]) -> syn::Result<Option<String>> {
    let mut rename = None;
    for attr in attrs.iter().filter(|a| a.path().is_ident("serde")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename") {
                rename = Some(meta.value()?.parse::<LitStr>()?.value());
            } else if meta.input.peek(syn::Token![=]) {
                let _: Expr = meta.value()?.parse()?;
            } else if meta.input.peek(syn::token::Paren) {
                let _: Tokens = meta.input.parse()?;
            }
            Ok(())
        })?;
    }
    Ok(rename)
}

/// serde's `rename_all` for a field written in `snake_case`.
fn rename_field(field: &str, rule: Option<&str>) -> String {
    let pascal = || {
        let mut out = String::new();
        let mut upper = true;
        for c in field.chars() {
            if c == '_' {
                upper = true;
            } else if upper {
                out.extend(c.to_uppercase());
                upper = false;
            } else {
                out.push(c);
            }
        }
        out
    };
    match rule {
        Some("camelCase") => {
            let p = pascal();
            let mut chars = p.chars();
            chars.next().map_or_default(|f| f.to_lowercase().chain(chars).collect())
        }
        Some("PascalCase") => pascal(),
        Some("UPPERCASE" | "SCREAMING_SNAKE_CASE") => field.to_ascii_uppercase(),
        Some("kebab-case") => field.replace('_', "-"),
        Some("SCREAMING-KEBAB-CASE") => field.to_ascii_uppercase().replace('_', "-"),
        _ => field.to_owned(),
    }
}

/// serde's `rename_all` for a variant written in `PascalCase`.
fn rename_variant(variant: &str, rule: Option<&str>) -> String {
    let snake = || {
        let mut out = String::new();
        for (i, c) in variant.char_indices() {
            if i > 0 && c.is_uppercase() {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        }
        out
    };
    match rule {
        Some("lowercase") => variant.to_ascii_lowercase(),
        Some("UPPERCASE") => variant.to_ascii_uppercase(),
        Some("camelCase") => {
            let mut chars = variant.chars();
            chars.next().map_or_default(|f| f.to_lowercase().chain(chars).collect())
        }
        Some("snake_case") => snake(),
        Some("SCREAMING_SNAKE_CASE") => snake().to_ascii_uppercase(),
        Some("kebab-case") => snake().replace('_', "-"),
        Some("SCREAMING-KEBAB-CASE") => snake().to_ascii_uppercase().replace('_', "-"),
        _ => variant.to_owned(),
    }
}
