//! Tools that change the simulation.

use super::*;

pub(super) fn changing() -> Vec<Tool> {
    let done = || {
        json!({
            "error": error(), "status": s7_state(),
            "written": list(json!({"name": text(MAX_NAME), "value": text(MAX_VALUE)})),
        })
    };
    let lad = || json!({"error": error(), "values": lad_values()});
    vec![
        tool(
            S7_CONTROL,
            "Control the simulated S7 CPU",
            "load puts the open project into it, with start values. run, pause, stop; step does \
             `scans` scans (1) and pauses; cold restarts with start values, warm keeps retentive \
             data; save and restore keep and bring back one state. cycleMs and speed (0 = as fast as \
             possible, 1 = real time, at least 0.01) can go along with any action, or alone with settings. The user \
             sees all of it in the window.",
            input(
                json!({
                    "assetId": asset_id(),
                    "action": {"enum": ["load", "run", "pause", "stop", "step", "cold", "warm",
                        "save", "restore", "settings"]},
                    "cpu": cpu(),
                    "scans": {"type": "integer", "minimum": 1, "maximum": MAX_STEPS},
                    "cycleMs": cycle(),
                    "speed": {"type": "number", "minimum": 0, "maximum": 100},
                }),
                &["assetId", "action"],
            ),
            object(json!({"error": error(), "status": s7_state()})),
        ),
        tool(
            S7_WRITE,
            "Write values of the simulated S7 CPU",
            "Writes variables once, between two scans; the program may overwrite them. Use \
             s7_force_values to hold one. If one name or value is wrong, nothing is written.",
            input(
                json!({"assetId": asset_id(), "values": given("value by name", false)}),
                &["assetId", "values"],
            ),
            object(done()),
        ),
        tool(
            S7_FORCE,
            "Force values of the simulated S7 CPU",
            "Holds variables at a value until they are let go: null, or releaseAll for every force, \
             also those of the user.",
            input(
                json!({
                    "assetId": asset_id(),
                    "values": given("value by name; null lets go", true),
                    "releaseAll": flag(),
                }),
                &["assetId"],
            ),
            object(done()),
        ),
        tool(
            S7_STARTS,
            "Change start values of an S7 project",
            "Changes start values in data blocks of the open project, by the name of the variable. \
             A loaded simulation starts again with the new start values and runs on; the project in \
             the window has them when the user agrees. All or nothing. The project in TIA Portal is not changed: the user \
             sends the block there from the window.",
            input(
                json!({
                    "assetId": asset_id(), "cpu": cpu(),
                    "values": given("start value by name, e.g. \"DB\".member", false),
                }),
                &["assetId", "values"],
            ),
            object(json!({
                "error": error(),
                "changed": list(json!({
                    "name": text(MAX_NAME), "before": text(MAX_VALUE), "after": text(MAX_VALUE),
                })),
                "restarted": flag(),
                "lostForces": {"type": "array", "items": text(MAX_NAME)},
            })),
        ),
        tool(
            S7_PLANT,
            "Operate the simulated machines",
            "launch presses the start buttons of the plant description. trip lets a drive fail and \
             untrip takes the reason away: give its name. move puts the carrier `name` on `track` at \
             the place `at`. s7_get_status has the names.",
            input(
                json!({
                    "assetId": asset_id(),
                    "action": {"enum": ["launch", "trip", "untrip", "move"]},
                    "name": text(200), "track": text(200),
                    "at": {"type": "number", "minimum": 0},
                }),
                &["assetId", "action"],
            ),
            object(json!({"error": error(), "status": s7_state()})),
        ),
        tool(
            S7_SAVE_SCENE,
            "Change the simulation setup and the visualization",
            "Changes entries of the lists that s7_get_scene part=guide describes, and offers them \
             to the user, who takes them up in the window. base is the revision that you have read. put replaces the \
             entries with the same key and appends new ones. Wrong entries are refused as a whole; \
             variables that the program does not have are saved and told in problems. checkOnly \
             saves nothing. New machines work in a loaded simulation at once. fill makes groups of \
             signals; map puts all signals without a place onto one screen. Groups are proposals \
             until the user approves them in the window.",
            input(
                json!({
                    "assetId": asset_id(),
                    "base": text(12),
                    "cpu": cpu(),
                    "checkOnly": flag(),
                    "settings": input(json!({
                        "plantName": text(200), "hmiName": text(200),
                        "spacing": {"type": "number", "minimum": 0},
                    }), &[]),
                    "changes": {"type": "array", "maxItems": 50, "items": input(json!({
                        "list": {"enum": scene_lists()},
                        "screen": {"type": "string", "maxLength": 200, "description":
                            "id of the screen, for hmi.items"},
                        "clear": {"type": "boolean", "description": "empties the list first"},
                        "put": {"type": "array", "maxItems": 500, "items": {"type": "object"}},
                        "remove": names(500, "keys of entries"),
                        "fill": {"type": "array", "maxItems": 50, "items": input(json!({
                            "id": name(), "x": {"type": "number"}, "y": {"type": "number"},
                            "label": {"type": "string", "maxLength": 200},
                            "columns": {"type": "integer", "minimum": 1, "maximum": 64},
                            "from": signal_filter(),
                        }), &["id", "x", "y", "from"])},
                    }), &["list"])},
                    "map": flag(),
                }),
                &["assetId", "base"],
            ),
            object(json!({
                "error": error(), "saved": flag(), "revision": text(12),
                "problemsTotal": count(),
                "problems": {"type": "array", "items": text(MAX_VALUE)},
                "signalsWithoutPlace": count(),
            })),
        ),
        tool(
            LAD_CONTROL,
            "Control the ladder simulation",
            "run and stop the program of the ladder editor that is loaded; reset clears its memory \
             while it is stopped; cycleMs (5 to 100) goes along with any action, or alone with \
             settings. A new program is handed in with submit_proposal.",
            input(
                json!({
                    "assetId": asset_id(),
                    "action": {"enum": ["run", "stop", "reset", "settings"]},
                    "cycleMs": {"type": "integer", "minimum": 5, "maximum": 100},
                }),
                &["assetId", "action"],
            ),
            object(json!({
                "error": error(), "state": {"enum": ["stop", "run", "fault"]}, "cycleMs": count(),
            })),
        ),
        tool(
            LAD_WRITE,
            "Write values of the ladder simulation",
            "Writes once, by address (I0, Q1, M2, R10, MR3, IW0) or tag: true, false or 0 to 65535. The \
             program may overwrite them. If one is wrong, nothing is written.",
            input(
                json!({"assetId": asset_id(), "values": crate::industrial_mcp::contract::values("value by name")}),
                &["assetId", "values"],
            ),
            object(lad()),
        ),
        tool(
            LAD_FORCE,
            "Force values of the ladder simulation",
            "Holds values until they are let go: null, or releaseAll for every force, also those of \
             the user.",
            input(
                json!({
                    "assetId": asset_id(),
                    "values": {"type": "object", "maxProperties": project::MAX_VALUES,
                        "description": "value by address or tag; null lets go",
                        "additionalProperties": {"type": ["integer", "boolean", "null"]}},
                    "releaseAll": flag(),
                }),
                &["assetId"],
            ),
            object(lad()),
        ),
    ]
}
