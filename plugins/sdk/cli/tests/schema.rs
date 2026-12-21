use serde_json::{Value, json};
use wordperch_plugin::manifest::{self, API_MAJOR, FIELDS, Manifest};

fn schema() -> Result<Value, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../../tools/plugin-kit/plugin.schema.json",
        env!("CARGO_MANIFEST_DIR")
    );
    Ok(serde_json::from_str(&std::fs::read_to_string(&path)?)?)
}

#[test]
fn the_fields_are_the_sdks() {
    let schema = schema().expect("the schema");
    assert_eq!(
        schema["additionalProperties"],
        json!(false),
        "the kit refuses unknown fields"
    );
    let properties: Vec<&str> = schema["properties"]
        .as_object()
        .expect("properties")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(properties, FIELDS);
    assert_eq!(schema["properties"]["api"]["const"], json!(API_MAJOR));
    let required: Vec<&str> = schema["required"]
        .as_array()
        .expect("required")
        .iter()
        .map(|field| field.as_str().expect("text"))
        .collect();
    let full = json!({"id": "anki-export", "name": "Anki export", "version": "1.0.0", "api": 2, "apiMinor": 1,
        "description": "Sends your highlights to Anki.", "author": "A reader", "permissions": ["storage"],
        "settings": [{"key": "deck", "label": "Deck"}], "provides": [], "service": null, "data": null, "reads": []});
    assert_eq!(manifest::check(&full.to_string()).1.problems, Vec::<String>::new());
    for field in FIELDS {
        let mut without = full.clone();
        without.as_object_mut().expect("an object").remove(field);
        assert_eq!(
            Manifest::parse(&without.to_string()).is_err(),
            required.contains(&field),
            "{field}"
        );
    }
}
