//! What is in the project of TIA Portal now.

use super::*;

/// What the worker says about a project.
#[derive(Debug, Default, Deserialize)]
pub(super) struct Inspection {
    pub(super) project: String,
    #[serde(default)]
    pub(super) culture: String,
    pub(super) cpus: Vec<Value>,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Inventory {
    pub(super) blocks: Vec<OldBlock>,
    pub(super) tables: Vec<OldTable>,
}

#[derive(Debug, Deserialize)]
pub(super) struct OldBlock {
    pub(super) name: String,
    pub(super) kind: String,
    pub(super) number: u32,
    #[serde(default)]
    pub(super) protected: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct OldTable {
    pub(super) tags: Vec<OldTag>,
}

#[derive(Debug, Deserialize)]
pub(super) struct OldTag {
    pub(super) name: String,
    pub(super) address: String,
    pub(super) r#type: String,
    pub(super) accessible: bool,
    pub(super) writable: bool,
    pub(super) visible: bool,
}

pub(super) struct Prepared {
    pub(super) preview: Preview,
    pub(super) package: Package,
    pub(super) culture: String,
}

pub(super) fn strange(e: serde_json::Error) -> TiaError {
    TiaError::new("SDK_ERROR", format!("unexpected answer: {e}"))
}

pub(super) fn on_disk(e: std::io::Error) -> TiaError {
    TiaError::new("DISK", e.to_string())
}

pub(super) fn groups_of(project: &Project) -> Vec<String> {
    let mut groups: Vec<String> = Vec::new();
    for unit in &project.programs {
        let all = unit.program.metadata.get(keys::GROUPS);
        groups.extend(all.into_iter().flat_map(|g| g.lines()).map(String::from));
    }
    groups
}

/// Folders and the default tag table, as the worker found them.
pub(super) fn tree_of(answer: Option<&Value>) -> Tree {
    let mut tree = Tree::default();
    let Some(answer) = answer else {
        return tree;
    };
    let list = |key: &str| answer.get(key).and_then(Value::as_array);
    let groups = list("groups").into_iter().flatten();
    tree.groups = groups
        .filter_map(|g| Some(g.as_str()?.to_string()))
        .collect();
    for file in list("files").into_iter().flatten() {
        let text = |key: &str| file.get(key).and_then(Value::as_str).unwrap_or_default();
        match text("kind") {
            "tags" if file.get("default") == Some(&Value::Bool(true)) => {
                tree.default_table = text("name").to_string();
            }
            "block" => {
                let place = (text("name").to_string(), text("group").to_string());
                tree.blocks.extend([place]);
            }
            _ => {}
        }
    }
    tree
}
