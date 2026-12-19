use std::collections::BTreeSet;
use std::path::Path;

use quote::ToTokens;
use syn::{ImplItem, Item, ItemImpl, ItemMod, TraitItem, Visibility};
use wordperch_architecture::Workspace;

fn public(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}

fn render(tokens: &impl ToTokens) -> String {
    tokens.to_token_stream().to_string()
}

fn trait_surface(head: &str, items: &[TraitItem], out: &mut BTreeSet<String>) {
    for member in items {
        let line = match member {
            TraitItem::Fn(f) => render(&f.sig),
            TraitItem::Type(ty) => format!("type {}", render(ty)),
            TraitItem::Const(c) => format!("const {}", c.ident),
            other @ (TraitItem::Macro(_) | TraitItem::Verbatim(_) | _) => render(other),
        };
        out.insert(format!("{head}::{line}"));
    }
}

fn impl_surface(prefix: &str, block: &ItemImpl, out: &mut BTreeSet<String>) {
    let head = format!("{prefix}impl {}{}", render(&block.generics), render(&*block.self_ty));
    let trait_name = block.trait_.as_ref().map(|(_, p, _)| render(p));
    if let Some(name) = &trait_name {
        out.insert(format!("{head} : {name}"));
    }
    for member in &block.items {
        if let ImplItem::Fn(f) = member
            && (public(&f.vis) || trait_name.is_some())
        {
            out.insert(format!("{head}::{}", render(&f.sig)));
        }
    }
}

fn module_surface(prefix: &str, module: &ItemMod, dir: &Path, out: &mut BTreeSet<String>) {
    let nested = format!("{prefix}{}::", module.ident);
    if let Some((_, inner)) = &module.content {
        surface(&nested, inner, dir, out);
        return;
    }
    let file = dir.join(format!("{}.rs", module.ident));
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let parsed = syn::parse_file(&text).unwrap_or_else(|e| unreachable!("{}: {e}", file.display()));
    surface(&nested, &parsed.items, &dir.join(module.ident.to_string()), out);
}

fn surface(prefix: &str, items: &[Item], dir: &Path, out: &mut BTreeSet<String>) {
    for item in items {
        match item {
            Item::Fn(f) if public(&f.vis) => {
                out.insert(format!("{prefix}{}", render(&f.sig)));
            }
            Item::Struct(s) if public(&s.vis) => {
                out.insert(format!("{prefix}{}", render(s)));
            }
            Item::Enum(e) if public(&e.vis) => {
                out.insert(format!("{prefix}{}", render(e)));
            }
            Item::Const(c) if public(&c.vis) => {
                out.insert(format!("{prefix}const {}: {}", c.ident, render(&*c.ty)));
            }
            Item::Type(t) if public(&t.vis) => {
                out.insert(format!("{prefix}{}", render(t)));
            }
            Item::Use(u) if public(&u.vis) => {
                out.insert(format!("{prefix}{}", render(u)));
            }
            Item::Trait(t) if public(&t.vis) => {
                let head = format!("{prefix}trait {}{}", t.ident, render(&t.generics));
                out.insert(head.clone());
                trait_surface(&head, &t.items, out);
            }
            Item::Impl(block) => impl_surface(prefix, block, out),
            Item::Mod(m) if public(&m.vis) => module_surface(prefix, m, dir, out),
            Item::Macro(m) if m.attrs.iter().any(|a| a.path().is_ident("macro_export")) => {
                if let Some(name) = &m.ident {
                    out.insert(format!("macro {name}"));
                }
            }
            Item::Const(_)
            | Item::Enum(_)
            | Item::ExternCrate(_)
            | Item::Fn(_)
            | Item::ForeignMod(_)
            | Item::Macro(_)
            | Item::Mod(_)
            | Item::Static(_)
            | Item::Struct(_)
            | Item::Trait(_)
            | Item::TraitAlias(_)
            | Item::Type(_)
            | Item::Union(_)
            | Item::Use(_)
            | Item::Verbatim(_)
            | _ => {}
        }
    }
}

#[test]
fn contract_crates_change_their_surface_only_on_purpose() {
    let workspace = Workspace::load();
    let update = std::env::var_os("UPDATE_PUBLIC_API").is_some();
    let mut changed = Vec::new();
    for package in workspace.members() {
        if workspace.layer(&package.name).as_deref() != Some("api") {
            continue;
        }
        let dir = package
            .manifest_path
            .parent()
            .map_or_else(Default::default, |d| d.as_std_path().to_path_buf());
        let lib = dir.join("src/lib.rs");
        let text = std::fs::read_to_string(&lib).unwrap_or_default();
        let parsed = syn::parse_file(&text).unwrap_or_else(|e| unreachable!("{}: {e}", lib.display()));
        let mut out = BTreeSet::new();
        surface("", &parsed.items, &dir.join("src"), &mut out);
        let rendered: String = out.into_iter().map(|line| line + "\n").collect();
        let snapshot = dir.join("public-api.txt");
        if update {
            std::fs::write(&snapshot, &rendered).unwrap_or_else(|e| unreachable!("{e}"));
        } else if std::fs::read_to_string(&snapshot).unwrap_or_default() != rendered {
            changed.push(package.name.to_string());
        }
    }
    assert!(
        changed.is_empty(),
        "the public API of {changed:?} changed: review it, then run UPDATE_PUBLIC_API=1 cargo test -p wordperch-architecture"
    );
}

#[test]
fn every_contract_with_an_implementation_ships_contract_tests() {
    let workspace = Workspace::load();
    let pending = wordperch_architecture::allowed_set(&workspace.allowlist(), "contracts_pending");
    let mut missing = Vec::new();
    for package in workspace.members() {
        if workspace.layer(&package.name).as_deref() != Some("api") {
            continue;
        }
        let Some(domain) = package.name.strip_suffix("-api") else {
            continue;
        };
        let Some(implementation) = workspace.members().find(|p| p.name.as_str() == domain) else {
            continue;
        };
        if pending.contains(package.name.as_str()) {
            if package.features.contains_key("contract") {
                missing.push(format!(
                    "remove {} from contracts_pending in crates/architecture/allowlist.json",
                    package.name
                ));
            }
            continue;
        }
        if !package.features.contains_key("contract") {
            missing.push(format!("{}: a `contract` feature", package.name));
        }
        let tests = implementation
            .manifest_path
            .parent()
            .map(|d| d.join("tests/contract.rs"));
        if !tests.is_some_and(|t| t.exists()) {
            missing.push(format!("{domain}: tests/contract.rs"));
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}
