//! Building blocks of the schemas.

use super::*;

pub(super) fn word() -> Value {
    json!({"type": "integer", "minimum": 0, "maximum": 65_535})
}

pub(super) fn modbus_table() -> Value {
    json!({"enum": ["coil", "discrete", "holding", "input_reg"]})
}

pub(crate) fn values(description: &str) -> Value {
    json!({"type": "object", "description": description,
        "additionalProperties": {"type": ["integer", "boolean"]}})
}

pub(super) fn findings() -> Value {
    json!({"type": "array", "items": object(json!({
        "at": {"type": "string"}, "message": {"type": "string"},
    }))})
}

pub(super) fn check_result() -> Value {
    json!({
        "ok": {"type": "boolean"},
        "errors": findings(),
        "warnings": findings(),
        "networks": {"type": "array", "items": {"type": "string"}},
        "modbusTable": {"type": "array", "items": object(json!({
            "table": modbus_table(),
            "address": word(),
            "reference": {"type": "string"},
            "plc": {"type": "string"},
            "tag": {"type": "string"},
            "writable": {"type": "boolean"},
            "comment": {"type": "string"},
        }))},
    })
}

/// What a client sends as a project. Matches `ProjectSpec`.
pub(super) fn project_schema() -> Value {
    let part = |properties: Value, required: &[&str]| Value::Object(input(properties, required));
    let comment = json!({"type": "string", "maxLength": project::MAX_TEXT});
    let mut project = part(
        json!({
            "program": part(
                json!({
                    "name": {"type": "string", "minLength": 1, "maxLength": 40},
                    "description": {"type": "string", "maxLength": project::MAX_SUMMARY},
                    "networks": {"type": "array", "minItems": 1, "maxItems": project::MAX_NETWORKS,
                        "items": part(json!({
                            "comment": comment,
                            "logic": {"type": "string", "maxLength": project::MAX_LOGIC,
                                "description": "e.g. (Start_PB | Q0) & Stop_PB -> Q0"},
                            "enabled": {"type": "boolean", "description": "true if left out"},
                        }), &["logic"])},
                }),
                &["name", "networks"],
            ),
            "tags": {"type": "array", "maxItems": project::MAX_TAGS, "items": part(json!({
                "name": {"type": "string", "minLength": 1, "maxLength": 40},
                "address": {"type": "string", "description":
                    "I0, Q1, M2, R10, MR3 or IW0; for Siemens %I0.0, %MW10 or %DB1.DBW4"},
                "type": {"enum": ["bool", "word", "int", "u_int"]},
                "comment": comment,
            }), &["name", "address"])},
            "initialValues": values("first values of I, M, R and MR, by address or tag"),
            "modbusMap": part(
                json!({
                    "entries": {"type": "array", "maxItems": project::MAX_MAP_ENTRIES,
                        "items": part(json!({
                            "plc": {"type": "string", "description": "first PLC address or a tag"},
                            "table": modbus_table(),
                            "address": word(),
                            "count": {"type": "integer", "minimum": 1,
                                "maximum": project::MAX_MAP_COUNT},
                            "writable": {"type": "boolean"},
                            "comment": comment,
                        }), &["plc", "address"])},
                    "passUnmapped": {"type": "boolean"},
                }),
                &["entries"],
            ),
        }),
        &[],
    );
    if let Some(schema) = project.as_object_mut() {
        schema.insert(
            "description".into(),
            json!("the parts to change: program, tags, initialValues, modbusMap"),
        );
    }
    project
}

fn schema(properties: Value, required: Vec<Value>) -> JsonObject {
    let mut schema = JsonObject::new();
    schema.insert("type".into(), json!("object"));
    schema.insert("properties".into(), properties);
    schema.insert("required".into(), Value::Array(required));
    schema.insert("additionalProperties".into(), json!(false));
    schema
}

pub(crate) fn input(properties: Value, required: &[&str]) -> JsonObject {
    schema(
        properties,
        required.iter().map(|name| json!(name)).collect(),
    )
}

/// An object of a result, in which every field is always there.
pub(crate) fn object(properties: Value) -> JsonObject {
    let required = properties
        .as_object()
        .map(|fields| fields.keys().map(|name| json!(name)).collect())
        .unwrap_or_default();
    schema(properties, required)
}

pub(crate) fn text(max: usize) -> Value {
    json!({"type": "string", "maxLength": max})
}

pub(crate) fn asset_id() -> Value {
    json!({"type": "string", "minLength": 1, "maxLength": MAX_ID_CHARS})
}

pub(super) fn tag_id() -> Value {
    asset_id()
}

pub(super) fn tag_ids() -> Value {
    json!({"type": "array", "minItems": 1, "maxItems": MAX_TAGS, "uniqueItems": true,
        "items": tag_id()})
}

pub(super) fn value_type() -> Value {
    json!({"enum": ["bool", "uint16", "int16", "unsupported"]})
}

pub(super) fn quality() -> Value {
    json!({"enum": ["good", "uncertain", "bad", "unknown"]})
}

pub(super) fn freshness() -> Value {
    json!({"enum": ["fresh", "stale", "unknown"]})
}

pub(super) fn provenance() -> Value {
    json!({"enum": ["simulated"]})
}

pub(super) fn time(nullable: bool) -> Value {
    if nullable {
        json!({"type": ["string", "null"], "format": "date-time"})
    } else {
        json!({"type": "string", "format": "date-time"})
    }
}
