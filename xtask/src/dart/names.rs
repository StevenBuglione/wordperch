const DART_CORE: &[&str] = &[
    "Error",
    "Exception",
    "Object",
    "Type",
    "Function",
    "Record",
    "Duration",
    "Uri",
    "Map",
    "List",
    "Set",
    "Iterable",
    "Iterator",
    "Pattern",
    "Match",
    "RegExp",
    "Symbol",
    "Stream",
    "Future",
    "Sink",
    "Comparable",
    "Enum",
    "Null",
    "Never",
    "Invocation",
    "StackTrace",
    "DateTime",
    "BigInt",
    "Runes",
    "StringBuffer",
    "Expando",
    "WeakReference",
    "Finalizer",
    "Json",
    "String",
    "Operation",
];

pub(super) fn class_name(component: &str) -> String {
    let base = pascal(component);
    if DART_CORE.contains(&base.as_str()) {
        format!("Api{base}")
    } else {
        base
    }
}

const DART_RESERVED: &[&str] = &[
    "assert",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "for",
    "if",
    "in",
    "is",
    "new",
    "null",
    "rethrow",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "var",
    "void",
    "while",
    "with",
    "await",
    "yield",
    "hashCode",
    "runtimeType",
    "toString",
    "toJson",
    "fromJson",
    "noSuchMethod",
    "values",
    "index",
    "wire",
    "name",
];

const DART_TYPES: &[&str] = &["bool", "double", "dynamic", "int", "num"];

pub(super) fn member(name: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for (i, c) in name.chars().enumerate() {
        if !c.is_ascii_alphanumeric() {
            upper = i > 0;
            continue;
        }
        if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else if out.is_empty() {
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, 'v');
    }
    if DART_RESERVED.contains(&out.as_str()) || DART_TYPES.contains(&out.as_str()) {
        out.push('_');
    }
    out
}

pub(super) fn pascal(text: &str) -> String {
    let mut out = String::new();
    let mut upper = true;
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            if upper {
                out.push(c.to_ascii_uppercase());
                upper = false;
            } else {
                out.push(c);
            }
        } else {
            upper = true;
        }
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, 'V');
    }
    out
}

pub(super) fn quote(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('$', "\\$")
        .replace('\n', "\\n");
    format!("'{escaped}'")
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: &str = "assert await break case catch class const continue default do else enum extends false final \
                         finally for if in is new null rethrow return super switch this throw true try var void while \
                         with yield";

    #[test]
    fn a_field_never_takes_a_reserved_word_or_the_name_of_a_built_in_type() {
        for word in WORDS
            .split_whitespace()
            .chain(["bool", "double", "dynamic", "int", "num"])
        {
            assert_eq!(member(word), format!("{word}_"));
        }
        for (name, expected) in [
            ("double-page", "doublePage"),
            ("number", "number"),
            ("Double", "double_"),
        ] {
            assert_eq!(member(name), expected);
        }
        for (name, expected) in [("double", "Double"), ("list", "ApiList"), ("string", "ApiString")] {
            assert_eq!(class_name(name), expected);
        }
    }
}
