use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens};
use quote::quote;
use syn::meta::ParseNestedMeta;
use syn::spanned::Spanned;
use syn::{Attribute, Data, DataEnum, DeriveInput, Expr, Fields, LitStr, Type, parse_macro_input};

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
    description: Option<String>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Serialized {
    #[default]
    Plain,
    Skipped,
    Flattened,
}

#[derive(Default)]
struct FieldOptions {
    optional: bool,
    nullable: bool,
    schema: Option<LitStr>,
    keywords: Vec<(&'static str, Tokens)>,
    rename: Option<String>,
    serialized: Serialized,
    description: Option<String>,
}

fn expand(input: &DeriveInput) -> syn::Result<Tokens> {
    let options = type_options(&input.attrs)?;
    let ident = &input.ident;
    let name = options.name.clone().unwrap_or_else(|| ident.to_string());
    let description = options.description.clone();
    let body = if let Some(schema) = &options.schema {
        quote! { ::wordperch_contract::wire::raw(#schema) }
    } else {
        match &input.data {
            Data::Struct(data) => struct_schema(&options, &data.fields, description.as_deref())?,
            Data::Enum(data) => enum_schema(&options, data, description.as_deref())?,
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
        impl #generics ::wordperch_contract::wire::Wire for #ident #type_generics #where_clause {
            fn reference(registry: &mut ::wordperch_contract::wire::Registry) -> ::wordperch_contract::wire::Value {
                let _ = &registry;
                #reference
            }
        }
    })
}

fn enum_schema(options: &TypeOptions, data: &DataEnum, description: Option<&str>) -> syn::Result<Tokens> {
    let mut values = Vec::new();
    for variant in &data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return Err(syn::Error::new(
                variant.span(),
                "Wire derives only string enums; give other enums #[wire(schema = \"...\")]",
            ));
        }
        let renamed = serde_rename(&variant.attrs)?;
        values
            .push(renamed.unwrap_or_else(|| rename_variant(&variant.ident.to_string(), options.rename_all.as_deref())));
    }
    let description = description.iter();
    Ok(quote! {{
        let mut schema = ::wordperch_contract::wire::Object::new();
        schema.insert("type".into(), "string".into());
        #( schema.insert("description".into(), #description.into()); )*
        schema.insert("enum".into(), ::wordperch_contract::wire::Value::Array(
            vec![#( ::wordperch_contract::wire::Value::from(#values) ),*]));
        ::wordperch_contract::wire::Value::Object(schema)
    }})
}

fn struct_schema(options: &TypeOptions, fields: &Fields, description: Option<&str>) -> syn::Result<Tokens> {
    if options.transparent {
        let field = fields
            .iter()
            .next()
            .ok_or_else(|| syn::Error::new(Span::call_site(), "a transparent type needs a field"))?;
        let ty = &field.ty;
        return Ok(quote! { <#ty as ::wordperch_contract::wire::Wire>::reference(registry) });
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
        if let Some(property) = field_property(options, field, &mut required)? {
            properties.push(property);
        }
    }
    let closed = options.closed;
    let min_properties = options.min_properties.iter();
    let description = description.into_iter();
    let required = if required.is_empty() {
        quote! {}
    } else {
        quote! {
            schema.insert("required".into(), ::wordperch_contract::wire::Value::Array(
                vec![#( ::wordperch_contract::wire::Value::from(#required) ),*]));
        }
    };
    Ok(quote! {{
        let mut schema = ::wordperch_contract::wire::Object::new();
        schema.insert("type".into(), "object".into());
        if #closed {
            schema.insert("additionalProperties".into(), false.into());
        }
        #( schema.insert("minProperties".into(), ::wordperch_contract::wire::Value::from(#min_properties)); )*
        #( schema.insert("description".into(), #description.into()); )*
        #required
        let mut properties = ::wordperch_contract::wire::Object::new();
        #( #properties )*
        schema.insert("properties".into(), ::wordperch_contract::wire::Value::Object(properties));
        ::wordperch_contract::wire::Value::Object(schema)
    }})
}

fn field_property(
    options: &TypeOptions,
    field: &syn::Field,
    required: &mut Vec<String>,
) -> syn::Result<Option<Tokens>> {
    let field_options = field_options(&field.attrs)?;
    if field_options.serialized == Serialized::Skipped {
        return Ok(None);
    }
    if field_options.serialized == Serialized::Flattened {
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
        quote! { ::wordperch_contract::wire::raw(#schema) }
    } else {
        match option_inner {
            Some(inner) if field_options.optional && !field_options.nullable => {
                quote! { <#inner as ::wordperch_contract::wire::Wire>::reference(registry) }
            }
            _ => {
                let ty = &field.ty;
                quote! { <#ty as ::wordperch_contract::wire::Wire>::reference(registry) }
            }
        }
    };
    if !field_options.optional {
        required.push(wire_name.clone());
    }
    let keys = field_options.keywords.iter().map(|(key, _)| *key);
    let values = field_options.keywords.iter().map(|(_, value)| value);
    let field_description = field_options.description.clone().into_iter();
    Ok(Some(quote! {{
        let mut property = #schema;
        #( ::wordperch_contract::wire::annotate(&mut property, "description", #field_description.into()); )*
        #( ::wordperch_contract::wire::annotate(&mut property, #keys, ::wordperch_contract::wire::Value::from(#values)); )*
        properties.insert(#wire_name.into(), property);
    }}))
}

fn option_inner(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else { return None };
    let segment = path.path.segments.last()?;
    if segment.ident != "Option" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };
    let syn::GenericArgument::Type(inner) = arguments.args.first()? else {
        return None;
    };
    Some(inner)
}

fn skip_serde_option(meta: &ParseNestedMeta<'_>) -> syn::Result<()> {
    if meta.input.peek(syn::Token![=]) {
        drop(meta.value()?.parse::<Expr>()?);
    } else if meta.input.peek(syn::token::Paren) {
        drop(meta.input.parse::<Tokens>()?);
    }
    Ok(())
}

fn type_options(attrs: &[Attribute]) -> syn::Result<TypeOptions> {
    let mut options = TypeOptions::default();
    for attr in attrs {
        if attr.path().is_ident("wire") {
            attr.parse_nested_meta(|meta| wire_type_option(&mut options, &meta))?;
        } else if attr.path().is_ident("serde") {
            attr.parse_nested_meta(|meta| serde_type_option(&mut options, &meta))?;
        }
    }
    Ok(options)
}

fn wire_type_option(options: &mut TypeOptions, meta: &ParseNestedMeta<'_>) -> syn::Result<()> {
    if meta.path.is_ident("inline") {
        options.inline = true;
    } else if meta.path.is_ident("name") {
        options.name = Some(meta.value()?.parse::<LitStr>()?.value());
    } else if meta.path.is_ident("schema") {
        options.schema = Some(meta.value()?.parse()?);
    } else if meta.path.is_ident("min_properties") {
        options.min_properties = Some(meta.value()?.parse()?);
    } else if meta.path.is_ident("description") {
        options.description = Some(meta.value()?.parse::<LitStr>()?.value());
    } else {
        return Err(meta.error("unknown wire option on a type"));
    }
    Ok(())
}

fn serde_type_option(options: &mut TypeOptions, meta: &ParseNestedMeta<'_>) -> syn::Result<()> {
    if meta.path.is_ident("rename_all") {
        options.rename_all = Some(meta.value()?.parse::<LitStr>()?.value());
    } else if meta.path.is_ident("deny_unknown_fields") {
        options.closed = true;
    } else if meta.path.is_ident("transparent") {
        options.transparent = true;
    } else {
        skip_serde_option(meta)?;
    }
    Ok(())
}

fn field_options(attrs: &[Attribute]) -> syn::Result<FieldOptions> {
    let mut options = FieldOptions::default();
    for attr in attrs {
        if attr.path().is_ident("wire") {
            attr.parse_nested_meta(|meta| wire_field_option(&mut options, &meta))?;
        } else if attr.path().is_ident("serde") {
            attr.parse_nested_meta(|meta| serde_field_option(&mut options, &meta))?;
        }
    }
    Ok(options)
}

fn wire_field_option(options: &mut FieldOptions, meta: &ParseNestedMeta<'_>) -> syn::Result<()> {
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
        "description" => {
            options.description = Some(meta.value()?.parse::<LitStr>()?.value());
            return Ok(());
        }
        "read_only" => {
            push_flag(options, "readOnly");
            return Ok(());
        }
        "write_only" => {
            push_flag(options, "writeOnly");
            return Ok(());
        }
        "deprecated" => {
            push_flag(options, "deprecated");
            return Ok(());
        }
        "default" => {
            let json: LitStr = meta.value()?.parse()?;
            options
                .keywords
                .push(("default", quote! { ::wordperch_contract::wire::raw(#json) }));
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
}

fn push_flag(options: &mut FieldOptions, name: &'static str) {
    options.keywords.push((name, quote! { true }));
}

fn serde_field_option(options: &mut FieldOptions, meta: &ParseNestedMeta<'_>) -> syn::Result<()> {
    if meta.path.is_ident("rename") {
        options.rename = Some(meta.value()?.parse::<LitStr>()?.value());
    } else if meta.path.is_ident("skip") {
        options.serialized = Serialized::Skipped;
    } else if meta.path.is_ident("flatten") {
        if options.serialized != Serialized::Skipped {
            options.serialized = Serialized::Flattened;
        }
    } else {
        skip_serde_option(meta)?;
    }
    Ok(())
}

fn serde_rename(attrs: &[Attribute]) -> syn::Result<Option<String>> {
    let mut rename = None;
    for attr in attrs.iter().filter(|a| a.path().is_ident("serde")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename") {
                rename = Some(meta.value()?.parse::<LitStr>()?.value());
                Ok(())
            } else {
                skip_serde_option(&meta)
            }
        })?;
    }
    Ok(rename)
}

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
