//! Two states of a project side by side: a branch, a version or what is in the window now.

use super::blocks::{self, BlockPair};
use super::project::{self, Change};
use super::repo::Version;
use super::{files, parse, Done, GitHub, Problem};
use crate::tia::service::TiaService;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A branch on GitHub, as it was when it was last looked at.
#[derive(Debug, Clone, Serialize)]
pub struct Branch {
    pub name: String,
    /// The one that this project is sent to.
    pub own: bool,
    pub last: Version,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Point {
    /// What is in the window, also when it is in no version yet.
    Now,
    Version {
        id: String,
    },
    /// Before the first version.
    Nothing,
}

/// The import from TIA Portal is left out of both projects: it is large. `blocks` has what differs in it.
#[derive(Debug, Serialize)]
pub struct Compared {
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub changes: Vec<Change>,
    pub blocks: Vec<BlockPair>,
}

impl GitHub {
    pub fn branches(&self, project: &str) -> Done<Vec<Branch>> {
        let repo = self.repo(project)?;
        let mut all: Vec<Branch> = repo
            .branches()?
            .into_iter()
            .map(|(name, tip)| {
                Ok(Branch {
                    own: name == repo.branch(),
                    last: repo.version(tip)?,
                    name,
                })
            })
            .collect::<Done<_>>()?;
        all.sort_by(|a, b| b.own.cmp(&a.own).then_with(|| a.name.cmp(&b.name)));
        Ok(all)
    }

    pub fn compare(&self, json: &str, sides: [&Point; 2], tia: &TiaService) -> Done<Compared> {
        let repo = self.repo(project::text(&parse(json)?, "id"))?;
        let read = |point: &Point| -> Done<Option<Value>> {
            Ok(match point {
                Point::Now => Some(self.pack(json, tia, &repo)?.0),
                Point::Version { id } => {
                    let text = repo.content(repo.id(id)?)?.ok_or(Problem::NoProject)?;
                    Some(project::stable(parse(&text)?))
                }
                Point::Nothing => None,
            })
        };
        let (mut before, mut after) = (read(sides[0])?, read(sides[1])?);
        let empty = Value::Object(Default::default());
        let changes = project::changes(
            before.as_ref().unwrap_or(&empty),
            after.as_ref().unwrap_or(&empty),
        );
        let blocks = blocks::between(
            before.as_ref().unwrap_or(&empty),
            after.as_ref().unwrap_or(&empty),
        );
        let blocks = blocks.map(|i| i.blocks).unwrap_or_default();
        for side in [&mut before, &mut after] {
            if let Some(fields) = side.as_mut().and_then(Value::as_object_mut) {
                fields.remove(files::IMPORT);
            }
        }
        Ok(Compared {
            before,
            after,
            changes,
            blocks,
        })
    }
}
