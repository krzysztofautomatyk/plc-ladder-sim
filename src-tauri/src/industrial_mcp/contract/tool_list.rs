//! The tools as a client sees them.

use super::*;

// ---------------------------------------------------------------------------
// Tools
// ---------------------------------------------------------------------------

/// Every tool of the server. Those of `tools::OPERATING` change the simulation, the others
/// only read.
pub static TOOLS: LazyLock<Vec<Tool>> = LazyLock::new(|| {
    let mut all = vec![
        tool(
            LIST_ASSETS,
            "List assets",
            "List the assets you may read. There is one: the simulator.",
            input(json!({}), &[]),
            object(json!({
                "assets": {"type": "array", "maxItems": 1, "items": object(json!({
                    "assetId": text(MAX_ID_CHARS),
                    "name": text(MAX_NAME_CHARS),
                    "kind": {"enum": ["simulator"]},
                    "provenance": provenance(),
                    "readableTags": {"type": "integer", "minimum": 0},
                }))},
            })),
        ),
        tool(
            DESCRIBE_TAGS,
            "Describe tags",
            "Names, addresses and types of the tags you may read. Give tagIds for chosen tags, \
             or none to go through all of them in the order of their ids: pass nextAfterTagId \
             as afterTagId to get the next page.",
            input(
                json!({
                    "assetId": asset_id(),
                    "tagIds": tag_ids(),
                    "afterTagId": tag_id(),
                    "limit": {"type": "integer", "minimum": 1, "maximum": MAX_TAGS},
                }),
                &["assetId"],
            ),
            object(json!({
                "assetId": asset_id(),
                "tags": {"type": "array", "maxItems": MAX_TAGS, "items": object(json!({
                    "tagId": tag_id(),
                    "name": text(MAX_NAME_CHARS),
                    "address": text(16),
                    "type": value_type(),
                    "unit": {"type": ["string", "null"], "maxLength": 32},
                    "comment": text(MAX_COMMENT_CHARS),
                }))},
                "nextAfterTagId": {"type": ["string", "null"], "maxLength": MAX_ID_CHARS},
            })),
        ),
        tool(
            READ_TAG_VALUES,
            "Read tag values",
            "Values of 1 to 100 tags, all from the same scan. maxAgeMs (default 1000) only sets \
             what counts as fresh; it never triggers a read of the source. A value of bad or \
             unknown quality is null. One tag you may not read refuses the whole request.",
            input(
                json!({
                    "assetId": asset_id(),
                    "tagIds": tag_ids(),
                    "maxAgeMs": {"type": "integer", "minimum": 0, "maximum": LARGEST_MAX_AGE_MS},
                }),
                &["assetId", "tagIds"],
            ),
            object(json!({
                "assetId": asset_id(),
                "observedAtUtc": time(false),
                "values": {"type": "array", "maxItems": MAX_TAGS, "items": object(json!({
                    "tagId": tag_id(),
                    "value": {"type": ["boolean", "integer", "null"]},
                    "type": value_type(),
                    "unit": {"type": ["string", "null"], "maxLength": 32},
                    "sourceTimestampUtc": time(true),
                    "receivedAtUtc": time(true),
                    "acquisitionAgeMs": {"type": ["integer", "null"], "minimum": 0},
                    "sourceAgeMs": {"type": ["integer", "null"], "minimum": 0},
                    "freshnessBasis": {"enum": ["verified-acquisition", "unknown"]},
                    "quality": quality(),
                    "sourceStatus": text(32),
                    "freshness": freshness(),
                    "sequence": text(32),
                    "provenance": provenance(),
                }))},
            })),
        ),
        tool(
            GET_DATA_HEALTH,
            "Get data health",
            "Whether the simulator runs and how old its data is.",
            input(json!({"assetId": asset_id()}), &["assetId"]),
            object(json!({
                "assetId": asset_id(),
                "observedAtUtc": time(false),
                "sourceStatus": text(32),
                "quality": quality(),
                "freshness": freshness(),
                "acquisitionAgeMs": {"type": ["integer", "null"], "minimum": 0},
                "sequence": text(32),
                "cycleMs": {"type": "integer", "minimum": 0},
                "lastScanUs": {"type": "integer", "minimum": 0},
                "provenance": provenance(),
            })),
        ),
        tool(
            GET_GUIDE,
            "Get the engineering guide",
            "How to write ladder networks, tests and Modbus maps for this PLC. Read it before the \
             other engineering tools.",
            input(json!({}), &[]),
            object(json!({"guide": text(20_000)})),
        ),
        tool(
            GET_PROJECT,
            "Get the current project",
            "The program that is loaded in the PLC, the tags, the Modbus map and how much memory \
             is allocated. Edits that the user has not loaded yet are not in it.",
            input(json!({"assetId": asset_id()}), &["assetId"]),
            object(json!({
                "controller": {"enum": ["plc_sim", "siemens"]},
                "program": {"type": ["object", "null"], "properties": {
                    "name": text(80),
                    "description": text(project::MAX_SUMMARY),
                    "networks": {"type": "array", "items": object(json!({
                        "comment": text(project::MAX_TEXT),
                        "logic": {"type": "string"},
                        "enabled": {"type": "boolean"},
                    }))},
                }, "required": ["name", "description", "networks"], "additionalProperties": false},
                "tags": {"type": "array", "items": object(json!({
                    "name": text(80),
                    "address": text(32),
                    "type": {"enum": ["bool", "word", "int", "d_int", "u_int"]},
                    "comment": text(project::MAX_TEXT),
                }))},
                "modbusMap": object(json!({
                    "entries": {"type": "array", "items": object(json!({
                        "plc": text(32),
                        "table": modbus_table(),
                        "address": word(),
                        "count": word(),
                        "writable": {"type": "boolean"},
                        "comment": text(project::MAX_TEXT),
                    }))},
                    "passUnmapped": {"type": "boolean"},
                })),
                "allocated": object(json!({
                    "I": word(), "Q": word(), "M": word(), "R": word(), "MR": word(), "T": word(),
                    "C": word(),
                })),
                "runState": {"enum": ["stop", "run", "fault"]},
            })),
        ),
        tool(
            CHECK_PROJECT,
            "Check a project",
            "Compiles a project without loading it. Gives errors with their place, warnings about \
             likely mistakes, the networks as the PLC understands them and the Modbus table with \
             SCADA references.",
            input(
                json!({"assetId": asset_id(), "project": project_schema()}),
                &["assetId", "project"],
            ),
            object(check_result()),
        ),
        tool(
            TEST_PROGRAM,
            "Test a program",
            "Runs the project through a scenario on a memory of its own, in virtual time. Gives \
             for each step what did not meet `expect` and the watched values, and when watched \
             bits changed. The running simulator is not touched.",
            input(
                json!({
                    "assetId": asset_id(),
                    "project": project_schema(),
                    "scenario": {"type": "object", "properties": {
                        "cycleMs": {"type": "integer", "minimum": 5, "maximum": 100,
                            "description": "scan cycle, 20 if left out"},
                        "steps": {"type": "array", "minItems": 1, "maxItems": project::MAX_STEPS,
                            "items": {"type": "object", "properties": {
                                "set": values("values to set first, by address or tag"),
                                "runMs": {"type": "integer", "minimum": 0,
                                    "maximum": project::MAX_RUN_MS},
                                "expect": values("values expected after the run"),
                            }, "required": ["runMs"], "additionalProperties": false}},
                        "watch": {"type": "array", "maxItems": project::MAX_WATCH,
                            "items": {"type": "string"},
                            "description": "addresses or tags to report"},
                    }, "required": ["steps"], "additionalProperties": false},
                }),
                &["assetId", "project", "scenario"],
            ),
            object(json!({
                "ran": {"type": "boolean"},
                "errors": findings(),
                "passed": {"type": "boolean"},
                "fault": {"type": ["object", "null"], "properties": {
                    "step": {"type": "integer"},
                    "atMs": {"type": "integer"},
                    "reason": {"type": "string"},
                }, "required": ["step", "atMs", "reason"], "additionalProperties": false},
                "steps": {"type": "array", "items": object(json!({
                    "step": {"type": "integer"},
                    "atMs": {"type": "integer"},
                    "passed": {"type": "boolean"},
                    "failed": {"type": "array", "items": object(json!({
                        "name": {"type": "string"},
                        "expected": word(),
                        "actual": {"type": ["integer", "null"]},
                    }))},
                    "watch": {"type": "object", "additionalProperties": {"type": ["integer", "null"]}},
                }))},
                "changes": {"type": "array", "items": object(json!({
                    "atMs": {"type": "integer"},
                    "name": {"type": "string"},
                    "value": {"type": ["integer", "null"]},
                }))},
            })),
        ),
        proposing(tool(
            SUBMIT_PROPOSAL,
            "Submit a proposal",
            "Shows a project to the user, who applies or rejects it in the MCP view of the app. \
             Nothing changes until then. Only a project without errors is accepted; a new proposal \
             takes back your older one that still waits.",
            input(
                json!({
                    "assetId": asset_id(),
                    "title": {"type": "string", "minLength": 1, "maxLength": project::MAX_TITLE},
                    "summary": {"type": "string", "minLength": 1,
                        "maxLength": project::MAX_SUMMARY, "description":
                        "for the user, in their language: what it does, what was tested, what \
                         was assumed"},
                    "project": project_schema(),
                }),
                &["assetId", "title", "summary", "project"],
            ),
            object(json!({
                "accepted": {"type": "boolean"},
                "proposalId": {"type": ["string", "null"]},
                "errors": findings(),
                "warnings": findings(),
                "next": text(300),
            })),
        )),
        tool(
            GET_PROPOSAL,
            "Get the state of a proposal",
            "Whether the user has applied or rejected one of your proposals, and the note they left.",
            input(
                json!({"assetId": asset_id(), "proposalId": text(16)}),
                &["assetId", "proposalId"],
            ),
            object(json!({
                "proposalId": text(16),
                "title": text(project::MAX_TITLE),
                "state": {"enum": ["pending", "applying", "applied", "rejected", "superseded"]},
                "note": text(500),
            })),
        ),
        tool(
            TIA_STATUS,
            "Find TIA Portal",
            "The installed versions of TIA Portal and the running ones with their projects. With \
             processId also the CPUs of that project; TIA Portal may then ask the user for access.",
            input(
                json!({"assetId": asset_id(), "processId": {"type": "integer", "minimum": 1}}),
                &["assetId"],
            ),
            object(json!({
                "installedVersions": {"type": "array", "items": {"type": "integer"}},
                "sessions": {"type": "array", "items": object(json!({
                    "processId": {"type": "integer"},
                    "version": {"type": "integer"},
                    "project": text(400),
                }))},
                "cpus": {"type": "array", "items": object(json!({
                    "name": text(200), "type": text(200), "online": text(32),
                }))},
                "error": {"type": ["string", "null"]},
            })),
        ),
        tool(
            TIA_PREVIEW,
            "Preview a transfer to TIA Portal",
            "What a transfer of the project in the window would create, replace or keep in this CPU, \
             and what stops it. Changes nothing. Only for a project of the kind Siemens.",
            input(
                json!({"assetId": asset_id(), "target": tia_target()}),
                &["assetId", "target"],
            ),
            object(json!({
                "ready": {"type": "boolean"},
                "steps": {"type": "array", "items": object(json!({
                    "name": text(200), "kind": text(8),
                    "action": {"enum": ["create", "replace", "keep"]}, "detail": text(400),
                }))},
                "findings": tia_findings(),
                "error": {"type": ["string", "null"]},
            })),
        ),
        tool(
            TIA_READ,
            "Read a program from TIA Portal",
            "The program of a CPU in the notation of the engineering guide, with its tags. A network \
             that the editor cannot show is named in the findings. Changes nothing on either side.",
            input(
                json!({"assetId": asset_id(), "target": tia_target()}),
                &["assetId", "target"],
            ),
            object(json!({
                "blocks": {"type": "array", "items": object(json!({
                    "name": text(200), "kind": {"enum": ["OB", "FC"]},
                    "networks": {"type": "array", "items": {"type": "string"}},
                }))},
                "tags": {"type": "array", "items": object(json!({
                    "name": text(200), "address": text(32), "type": text(16),
                    "comment": text(project::MAX_TEXT),
                }))},
                "findings": tia_findings(),
                "error": {"type": ["string", "null"]},
            })),
        ),
        proposing(tool(
            TIA_REQUEST,
            "Ask for a transfer",
            "Asks the user for a transfer between the project in the window and TIA Portal: to_tia \
             or from_tia. The user sees the preview and starts or rejects it in the TIA Portal view \
             of the app; nothing happens before. A new request takes back your older one. It never \
             reaches a real PLC.",
            input(
                json!({
                    "assetId": asset_id(),
                    "direction": {"enum": ["to_tia", "from_tia"]},
                    "target": tia_target(),
                    "title": {"type": "string", "minLength": 1, "maxLength": project::MAX_TITLE},
                    "summary": {"type": "string", "minLength": 1,
                        "maxLength": project::MAX_SUMMARY},
                }),
                &["assetId", "direction", "target", "title", "summary"],
            ),
            object(json!({"transferId": text(16), "next": text(300)})),
        )),
        tool(
            TIA_RESULT,
            "Get the state of a transfer",
            "Whether the user has done or rejected a transfer that you asked for, and the result.",
            input(
                json!({"assetId": asset_id(), "transferId": text(16)}),
                &["assetId", "transferId"],
            ),
            object(json!({
                "transferId": text(16),
                "state": {"enum": ["pending", "done", "rejected", "superseded"]},
                "note": text(500),
            })),
        ),
    ];
    all.extend(crate::industrial_mcp::tools::all());
    all
});

fn tia_target() -> Value {
    let mut target = json!(object(json!({
        "processId": {"type": "integer", "minimum": 1},
        "version": {"type": "integer", "minimum": 17},
        "cpu": {"type": "string", "minLength": 1, "maxLength": 200},
    })));
    if let Some(fields) = target.as_object_mut() {
        let hint = "from tia_status: the running TIA Portal and the name of the CPU";
        fields.insert("description".into(), json!(hint));
    }
    target
}

fn tia_findings() -> Value {
    json!({"type": "array", "items": object(json!({
        "level": {"enum": ["error", "warning", "info"]},
        "at": text(400),
        "message": {"type": "string"},
    }))})
}

pub(crate) fn tool(
    name: &'static str,
    title: &str,
    description: &'static str,
    input: JsonObject,
    output: JsonObject,
) -> Tool {
    Tool::new(name, description, Arc::new(input))
        .with_title(title)
        .with_raw_output_schema(Arc::new(output))
        .with_annotations(ToolAnnotations::from_raw(
            None,
            Some(true),
            Some(false),
            Some(true),
            Some(false),
        ))
}

/// It leaves something behind, though nothing in the simulator changes.
fn proposing(tool: Tool) -> Tool {
    tool.with_annotations(ToolAnnotations::from_raw(
        None,
        Some(false),
        Some(false),
        Some(false),
        Some(false),
    ))
}
