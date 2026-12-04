use serde_json::{Map, Value, json};

const JSON_TYPES: [&str; 6] = ["string", "number", "boolean", "object", "array", "null"];

const STRING: &[&str] = &[
    "minLength",
    "maxLength",
    "pattern",
    "format",
    "contentEncoding",
    "contentMediaType",
];
const NUMBER: &[&str] = &[
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "multipleOf",
    "format",
];
const ARRAY: &[&str] = &[
    "items",
    "prefixItems",
    "minItems",
    "maxItems",
    "uniqueItems",
    "contains",
    "minContains",
    "maxContains",
    "unevaluatedItems",
];
const OBJECT: &[&str] = &[
    "properties",
    "required",
    "additionalProperties",
    "patternProperties",
    "propertyNames",
    "minProperties",
    "maxProperties",
    "dependentRequired",
    "dependentSchemas",
    "unevaluatedProperties",
];

const SUBSCHEMA: &[&str] = &[
    "items",
    "contains",
    "not",
    "propertyNames",
    "if",
    "then",
    "else",
    "additionalProperties",
    "unevaluatedProperties",
    "unevaluatedItems",
    "contentSchema",
];
const SUBSCHEMA_LISTS: &[&str] = &["allOf", "anyOf", "oneOf", "prefixItems"];
const SUBSCHEMA_MAPS: &[&str] = &[
    "properties",
    "patternProperties",
    "dependentSchemas",
    "$defs",
];
// Keywords that only describe a value; a schema with nothing else accepts any value.
const ANNOTATIONS: &[&str] = &[
    "description",
    "title",
    "default",
    "examples",
    "example",
    "deprecated",
    "readOnly",
    "writeOnly",
    "$comment",
];
// `additionalProperties` and its kin take `true` where every other keyword wants a schema object.
const BOOLEAN_VALUED: &[&str] = &["additionalProperties", "unevaluatedProperties"];

fn keywords_of(kind: &str) -> &'static [&'static str] {
    match kind {
        "string" => STRING,
        "number" | "integer" => NUMBER,
        "array" => ARRAY,
        "object" => OBJECT,
        _ => &[],
    }
}

fn is_kind(value: &Value, kind: &str) -> bool {
    match kind {
        "string" => value.is_string(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "null" => value.is_null(),
        _ => false,
    }
}

// Tool schemas are JSON Schema 2020-12, where `"type": ["string", "null"]` is legal, but clients
// that map them onto a single-`type` dialect (Gemini's function declarations, the MCP Inspector's
// portability lint) need one `type` per branch, and a value that may be anything spelled out.
pub fn portable(schema: &mut Value) {
    if let Value::Object(node) = schema {
        rewrite(node);
    }
}

fn rewrite(node: &mut Map<String, Value>) {
    split_types(node);
    for key in SUBSCHEMA {
        match node.get_mut(*key) {
            Some(Value::Object(child)) if accepts_anything(child) => {
                let any = if BOOLEAN_VALUED.contains(key) && child.is_empty() {
                    Value::Bool(true)
                } else {
                    any_value(std::mem::take(child))
                };
                node.insert((*key).to_owned(), any);
            }
            Some(Value::Object(child)) => rewrite(child),
            _ => {}
        }
    }
    for key in SUBSCHEMA_LISTS {
        if let Some(Value::Array(items)) = node.get_mut(*key) {
            for item in items {
                if let Value::Object(child) = item {
                    rewrite(child);
                }
            }
        }
    }
    for key in SUBSCHEMA_MAPS {
        if let Some(Value::Object(map)) = node.get_mut(*key) {
            for child in map.values_mut() {
                match child {
                    Value::Object(c) if accepts_anything(c) && *key != "$defs" => {
                        *child = any_value(std::mem::take(c));
                    }
                    Value::Object(c) => rewrite(c),
                    _ => {}
                }
            }
        }
    }
}

fn accepts_anything(node: &Map<String, Value>) -> bool {
    node.keys().all(|k| ANNOTATIONS.contains(&k.as_str()))
}

fn any_value(mut annotations: Map<String, Value>) -> Value {
    let branches: Vec<Value> = JSON_TYPES.iter().map(|t| json!({ "type": t })).collect();
    annotations.insert("anyOf".to_owned(), Value::Array(branches));
    Value::Object(annotations)
}

fn split_types(node: &mut Map<String, Value>) {
    let Some(Value::Array(types)) = node.get("type") else {
        return;
    };
    let kinds: Vec<String> = types
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    node.remove("type");
    if let [only] = kinds.as_slice() {
        node.insert("type".to_owned(), json!(only));
        return;
    }
    let mut moved: Map<String, Value> = Map::new();
    for kind in &kinds {
        for key in keywords_of(kind) {
            if let Some(v) = node.remove(*key) {
                moved.insert((*key).to_owned(), v);
            }
        }
    }
    let values = |key: &str, kind: &str| -> Option<Value> {
        let all = node.get(key)?.as_array()?;
        Some(Value::Array(
            all.iter().filter(|v| is_kind(v, kind)).cloned().collect(),
        ))
    };
    let mut branches = Vec::with_capacity(kinds.len());
    for kind in &kinds {
        let mut branch = Map::new();
        branch.insert("type".to_owned(), json!(kind));
        for key in keywords_of(kind) {
            if let Some(v) = moved.get(*key) {
                branch.insert((*key).to_owned(), v.clone());
            }
        }
        if let Some(Value::Array(e)) = values("enum", kind) {
            if e.is_empty() {
                continue;
            }
            if kind != "null" {
                branch.insert("enum".to_owned(), Value::Array(e));
            }
        }
        if let Some(c) = node.get("const")
            && !is_kind(c, kind)
        {
            continue;
        }
        let mut branch = Value::Object(branch);
        if let Value::Object(b) = &mut branch {
            rewrite(b);
        }
        branches.push(branch);
    }
    node.remove("enum");
    if let Some(existing) = node.remove("anyOf") {
        let mut all = match node.remove("allOf") {
            Some(Value::Array(a)) => a,
            _ => Vec::new(),
        };
        all.push(json!({ "anyOf": existing }));
        node.insert("allOf".to_owned(), Value::Array(all));
    }
    node.insert("anyOf".to_owned(), Value::Array(branches));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(v: Value) -> Value {
        let mut v = v;
        portable(&mut v);
        v
    }

    #[test]
    fn a_nullable_field_becomes_two_branches_with_its_constraints_on_the_typed_one() {
        assert_eq!(
            fixed(json!({
                "type": ["string", "null"],
                "description": "The currency.",
                "maxLength": 3,
                "format": "iso-4217",
            })),
            json!({
                "description": "The currency.",
                "anyOf": [
                    { "type": "string", "maxLength": 3, "format": "iso-4217" },
                    { "type": "null" },
                ],
            })
        );
        assert_eq!(
            fixed(json!({ "type": ["integer", "null"], "format": "int32", "minimum": 0 })),
            json!({ "anyOf": [{ "type": "integer", "format": "int32", "minimum": 0 }, { "type": "null" }] })
        );
    }

    #[test]
    fn an_enum_with_null_keeps_its_values_on_the_string_branch() {
        assert_eq!(
            fixed(json!({ "type": ["string", "null"], "enum": ["day", "week", null] })),
            json!({ "anyOf": [{ "type": "string", "enum": ["day", "week"] }, { "type": "null" }] })
        );
        assert_eq!(
            fixed(json!({ "type": ["string", "null"], "enum": ["day"] })),
            json!({ "anyOf": [{ "type": "string", "enum": ["day"] }] })
        );
    }

    #[test]
    fn nested_schemas_and_definitions_are_rewritten_too() {
        let v = fixed(json!({
            "type": "object",
            "properties": {
                "limits": {
                    "type": ["array", "null"],
                    "items": { "type": ["object", "null"], "properties": { "x": { "type": ["number", "null"] } } },
                },
            },
            "$defs": { "A": { "type": ["boolean", "null"] } },
        }));
        assert!(!v.to_string().contains("[\"array\",\"null\"]"), "{v}");
        let limits = &v["properties"]["limits"]["anyOf"][0];
        assert_eq!(limits["type"], "array");
        let item = &limits["items"]["anyOf"][0];
        assert_eq!(item["type"], "object");
        assert_eq!(
            item["properties"]["x"],
            json!({ "anyOf": [{ "type": "number" }, { "type": "null" }] })
        );
        assert_eq!(
            v["$defs"]["A"],
            json!({ "anyOf": [{ "type": "boolean" }, { "type": "null" }] })
        );
    }

    #[test]
    fn a_value_that_may_be_anything_says_so() {
        let v = fixed(json!({
            "type": "object",
            "properties": {
                "expected": { "description": "Text, or any JSON." },
                "input": { "type": "object", "additionalProperties": {} },
                "scorers": { "type": "array", "items": { "type": "object", "additionalProperties": {} } },
            },
        }));
        let expected = &v["properties"]["expected"];
        assert_eq!(expected["description"], "Text, or any JSON.");
        assert_eq!(expected["anyOf"].as_array().unwrap().len(), 6);
        assert_eq!(v["properties"]["input"]["additionalProperties"], true);
        assert_eq!(
            v["properties"]["scorers"]["items"]["additionalProperties"],
            true
        );
    }

    #[test]
    fn single_types_and_existing_branches_stay_as_they_are() {
        let plain = json!({
            "type": "object",
            "properties": { "a": { "type": "string" }, "b": { "oneOf": [{ "type": "null" }, { "$ref": "#/$defs/B" }] } },
            "additionalProperties": false,
        });
        assert_eq!(fixed(plain.clone()), plain);
        assert_eq!(
            fixed(json!({ "type": ["string"] })),
            json!({ "type": "string" })
        );
    }
}
