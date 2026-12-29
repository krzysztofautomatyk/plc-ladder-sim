//! Tools that only read.

use super::*;

pub(super) fn reading() -> Vec<Tool> {
    let asset = || json!({"assetId": asset_id()});
    vec![
        tool(
            S7_LIST,
            "List an S7 project",
            "What the imported TIA Portal project in the window has: CPUs, blocks, data types, tag \
             tables, screens of the panels. Filter by kind (block, type, tags, watch, screen, \
             hmitags, alarms ...) and by a part of the name; nextOffset gives the next page.",
            input(
                json!({
                    "assetId": asset_id(),
                    "kind": text(32),
                    "query": text(200),
                    "offset": count(),
                    "limit": {"type": "integer", "minimum": 1, "maximum": MAX_PAGE},
                }),
                &["assetId"],
            ),
            object(json!({
                "error": error(),
                "project": text(200),
                "cpus": list(json!({"name": text(200), "type": text(200)})),
                "panels": {"type": "array", "items": text(200)},
                "parts": {"type": "array", "items": text(64)},
                "total": count(),
                "items": list(json!({
                    "id": count(), "kind": text(32), "name": text(200), "label": text(300),
                    "group": text(400), "of": text(200), "changedHere": flag(), "protected": flag(),
                    "hasCode": flag(),
                })),
                "nextOffset": {"type": ["integer", "null"]},
            })),
        ),
        tool(
            S7_ITEM,
            "Read an S7 block",
            "One item of the project as text, by id or by name: interface with types, addresses, \
             comments and start values, then every network (LAD and FBD as expressions, SCL and STL \
             as written). part instead gives `hardware`, `messages` of the compiler or one of the \
             tables from s7_list_items. A long text comes in pages: pass nextOffset as offset.",
            input(
                json!({
                    "assetId": asset_id(), "id": count(), "name": text(200), "part": text(64),
                    "offset": count(),
                }),
                &["assetId"],
            ),
            object(json!({
                "error": error(), "title": text(500), "text": text(PAGE_CHARS), "total": count(),
                "nextOffset": {"type": ["integer", "null"]},
            })),
        ),
        tool(
            S7_FIND,
            "Search an S7 project",
            "what=text looks for words in names, comments, networks and code. what=uses gives every \
             place that reads (R) or writes (W) a variable, also on the panels: query \
             \"DB\".member or \"Tag\". what=calls gives who calls the block in query and what it \
             calls. what=problems reports outputs written twice and unused blocks, without a query.",
            input(
                json!({
                    "assetId": asset_id(),
                    "what": {"enum": ["text", "uses", "calls", "problems"]},
                    "query": text(200),
                }),
                &["assetId", "what"],
            ),
            object(json!({
                "error": error(),
                "total": count(),
                "hits": list(json!({
                    "kind": text(32), "id": count(), "item": text(300), "network": count(),
                    "text": text(MAX_VALUE), "more": text(MAX_VALUE),
                })),
            })),
        ),
        tool(
            S7_STATUS,
            "Get the state of the simulated S7 CPU",
            "Whether it runs, its events and faults, forced variables, what the simulator leaves out \
             or does differently (notes), and the simulated machines around it. openProject is false \
             when it holds another program than the window has open.",
            input(asset(), &["assetId"]),
            object(json!({
                "status": s7_state(),
                "scanUs": count(),
                "scanUsMax": count(),
                "events": events(),
                "forced": list(json!({"name": text(MAX_NAME), "value": text(MAX_VALUE)})),
                "notesTotal": count(),
                "notes": list(json!({
                    "kind": text(32), "text": text(MAX_VALUE), "id": count(), "network": count(),
                })),
                "plant": {"type": ["object", "null"], "properties": {
                    "name": text(200),
                    "drives": list(json!({
                        "name": text(200), "state": text(32), "speed": {"type": "number"},
                        "setpoint": {"type": "number"}, "control": text(8), "status": text(8),
                    })),
                    "tracks": list(json!({"name": text(200), "length": {"type": "number"}})),
                    "carriers": list(json!({
                        "name": text(200), "track": text(200), "at": {"type": "number"},
                    })),
                    "problems": {"type": "array", "items": text(MAX_VALUE)},
                }, "required": ["name", "drives", "tracks", "carriers", "problems"],
                    "additionalProperties": false},
            })),
        ),
        tool(
            S7_READ,
            "Read values of the simulated S7 CPU",
            "Present values by name: \"DB\".member[3], \"Tag\", %I0.0, %MW20. The name of a whole data \
             block, structure or array gives everything in it. All are from the same scan. Values of \
             a block's own (#local) cannot be read; for a function block read its instance data block.",
            input(
                json!({"assetId": asset_id(), "names": names(MAX_READ, "variables")}),
                &["assetId", "names"],
            ),
            object(json!({
                "error": error(),
                "state": text(8),
                "nowMs": {"type": "integer"},
                "values": list(json!({
                    "name": text(MAX_NAME), "value": text(MAX_VALUE), "type": text(200),
                    "forced": flag(),
                })),
                "unknown": {"type": "array", "items": text(MAX_NAME)},
                "cutOff": flag(),
            })),
        ),
        tool(
            S7_TEST,
            "Test the S7 program on a copy",
            "Runs the program on a CPU of its own in virtual time; the simulation in the window is not \
             touched. Each step sets values, forces some (null lets go), runs for runMs and compares \
             with expect. from=start_values begins like a cold start, present begins with a copy of \
             the running simulation. A plant that is in the simulation takes part. Values are written \
             as in TIA Portal: true, 12, 2.5, \"T#3s\", \"16#FF\". At most one hour of simulated time and one \
             minute of computing; a big program may run slower than the real one.",
            input(
                json!({
                    "assetId": asset_id(),
                    "cpu": cpu(),
                    "from": {"enum": ["start_values", "present"]},
                    "cycleMs": cycle(),
                    "steps": {"type": "array", "minItems": 1, "maxItems": trial::MAX_STEPS,
                        "items": input(json!({
                            "launch": {"type": "boolean", "description":
                                "presses the start buttons of the plant description"},
                            "set": given("values to write once, before the run", false),
                            "force": given("values to hold from now on; null lets go", true),
                            "runMs": {"type": "integer", "minimum": 0,
                                "maximum": trial::MAX_RUN_MS},
                            "expect": given("values expected after the run", false),
                        }), &["runMs"])},
                    "watch": names(trial::MAX_WATCH,
                        "variables to report after each step; bits also at every change"),
                }),
                &["assetId", "steps"],
            ),
            object(json!({
                "error": error(),
                "passed": flag(),
                "lineRuns": {"type": ["boolean", "null"]},
                "steps": list(json!({
                    "step": count(), "atMs": {"type": "integer"}, "passed": flag(),
                    "failed": list(json!({
                        "name": text(MAX_NAME), "expected": text(MAX_VALUE),
                        "actual": text(MAX_VALUE),
                    })),
                    "watch": {"type": "object", "additionalProperties": text(MAX_VALUE)},
                    "notReady": list(json!({
                        "label": text(MAX_NAME), "due": flag(), "error": error(),
                        "missing": list(json!({
                            "name": text(MAX_NAME), "value": text(MAX_VALUE),
                            "wanted": text(MAX_VALUE), "choice": flag(),
                        })),
                    })),
                })),
                "changes": list(json!({
                    "atMs": {"type": "integer"}, "name": text(MAX_NAME), "value": text(MAX_VALUE),
                })),
                "events": events(),
            })),
        ),
        tool(
            S7_SCENE,
            "Read the simulation setup and the visualization",
            "What is saved with the open project around the simulated CPU: signals that let the line \
             start, simulated machines, signals to operate, and the 2D visualization. part=guide \
             tells how to find the signals and how entries are written: read it first. \
             part=overview counts everything and lists screens and symbols; part=entries gives one \
             list as JSON; part=signals lists inputs and outputs that fit filter, with their module \
             and what is known about safety. The user edits the same things in the window.",
            input(
                json!({
                    "assetId": asset_id(),
                    "part": {"enum": ["overview", "guide", "entries", "signals"]},
                    "list": {"enum": scene_lists()},
                    "screen": {"type": "string", "maxLength": 200, "description":
                        "id of the screen, for hmi.items"},
                    "filter": signal_filter(),
                    "offset": count(),
                }),
                &["assetId", "part"],
            ),
            object(json!({
                "error": error(), "revision": text(12), "waiting": flag(),
                "text": text(PAGE_CHARS), "total": count(),
                "nextOffset": {"type": ["integer", "null"]},
            })),
        ),
        tool(
            APP_STATE,
            "Get the state of the application",
            "The ladder simulation (state, cycle, fault, forces), Modbus TCP, the S7 simulation, the \
             latest entries of the audit trail and warnings of the log. With names also values of the \
             ladder PLC, by address (I0, Q1, M2, R10) or tag.",
            input(
                json!({
                    "assetId": asset_id(),
                    "names": names(MAX_READ, "addresses or tags to read"),
                }),
                &["assetId"],
            ),
            object(json!({
                "error": error(),
                "ladder": object(json!({
                    "state": {"enum": ["stop", "run", "fault"]},
                    "program": text(200),
                    "cycleMs": count(),
                    "scans": count(),
                    "lastScanUs": count(),
                    "faultCode": count(),
                    "forces": list(json!({
                        "address": text(32), "value": {"type": "integer"},
                    })),
                })),
                "values": lad_values(),
                "modbus": {"type": ["object", "null"], "properties": {
                    "running": flag(), "port": count(), "writesAllowed": flag(),
                    "lastError": text(MAX_VALUE),
                }, "required": ["running", "port", "writesAllowed", "lastError"],
                    "additionalProperties": false},
                "s7": s7_state(),
                "audit": list(json!({
                    "at": text(40), "actor": text(64), "action": text(64),
                    "detail": text(MAX_VALUE),
                })),
                "log": list(json!({
                    "at": text(40), "level": text(8), "message": text(MAX_VALUE),
                })),
            })),
        ),
    ]
}
