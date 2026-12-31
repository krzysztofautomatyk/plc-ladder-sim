//! A project from GitHub into the application: where it is in the repository, taking it over, and what is said when
//! there is none.

use super::project;
use super::repo::{Repo, Spot};
use super::{full_name, parse, Done, GitHub, Loaded, Problem, TiaService, ARRIVING, OLD};
use crate::storage;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;

/// What a repository has for the application.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Arrival {
    /// It counts only after `arrived`.
    Ready { project: Loaded, spot: Spot },
    /// Several files, or none on the main branch: the user says which one.
    Choose { main: String, spots: Vec<Spot> },
    /// All branches and folders were looked through.
    Nothing { main: String, branches: Vec<String> },
}

/// The one that needs no question: the only project on the main branch.
fn obvious<'a>(spots: &'a [Spot], main: &str) -> Option<&'a Spot> {
    let mut here = spots.iter().filter(|s| s.branch == main);
    here.next().filter(|_| here.next().is_none())
}

impl GitHub {
    /// Fetches a repository and looks for the project in it. With `wanted` it is one of the places that were found.
    pub fn arrive(
        &self,
        name: &str,
        wanted: Option<&Spot>,
        token: &str,
        tia: &TiaService,
    ) -> Done<Arrival> {
        let _turn = self.turn.try_lock().ok_or(Problem::Busy)?;
        let name = full_name(name)?;
        let place = self.folder.join(ARRIVING);
        let found = self.look_into(name, wanted, token, tia);
        // Kept only for the next step: a repository of something else can be large.
        if !matches!(found, Ok(Arrival::Ready { .. } | Arrival::Choose { .. })) {
            if let Err(e) = self.clear(&place) {
                tracing::warn!(error = ?e, "the fetched repository was not removed");
            }
        }
        found
    }

    fn look_into(
        &self,
        name: &str,
        wanted: Option<&Spot>,
        token: &str,
        tia: &TiaService,
    ) -> Done<Arrival> {
        let (place, url) = (self.folder.join(ARRIVING), self.url(name));
        // After the question the repository is here already.
        let kept = match wanted {
            Some(_) => Repo::open(&place).ok().flatten(),
            None => None,
        };
        let kept = kept.filter(|repo| repo.url().is_ok_and(|u| u == url));
        let mut repo = match kept {
            Some(repo) => repo,
            None => {
                self.clear(&place)?;
                std::fs::create_dir_all(&self.folder).map_err(|e| Problem::Other(e.to_string()))?;
                Repo::clone(&place, &url, &self.access(token))?
            }
        };
        let main = repo.branch().to_string();
        let spots = repo.spots()?;
        let spot = match wanted {
            Some(wanted) => spots.iter().find(|s| s.same(wanted)),
            None => obvious(&spots, &main),
        };
        let Some(spot) = spot.cloned() else {
            return Ok(match spots.is_empty() {
                true => Arrival::Nothing {
                    branches: repo.branches()?.into_iter().map(|(name, _)| name).collect(),
                    main,
                },
                false => Arrival::Choose { main, spots },
            });
        };
        repo.settle(&spot)?;
        let head = repo.head().ok_or(Problem::Empty)?;
        let text = repo.content(head)?.ok_or(Problem::NoProject)?;
        let known = project::text(&parse(&text)?, "id").to_string();
        // A file from before projects had an id gets one that is the same on every computer.
        let id = match known.is_empty() {
            true => format!(
                "github-{}",
                hex::encode(Sha256::digest(name))
                    .get(..16)
                    .unwrap_or_default()
            ),
            false => known,
        };
        let mut project = self.loaded(&text, tia, Some(&id))?;
        project.linked = self.place(&project.id)?.exists();
        Ok(Arrival::Ready { project, spot })
    }

    /// The window has taken the fetched project over, or it links its own project to that repository.
    pub fn arrived(&self, project: &str) -> Done<()> {
        let _turn = self.turn.try_lock().ok_or(Problem::Busy)?;
        let (from, to) = (self.folder.join(ARRIVING), self.place(project)?);
        if !from.is_dir() {
            return Err(Problem::Stale);
        }
        let other = |e: std::io::Error| Problem::Other(e.to_string());
        // The repository that was here goes only when the new one stands in its place.
        let old = to.with_extension(OLD);
        self.clear(&old)?;
        let before = to.exists();
        if before {
            storage::rename(&to, &old).map_err(other)?;
        }
        if let Err(e) = storage::rename(&from, &to) {
            if before {
                if let Err(e) = storage::rename(&old, &to) {
                    tracing::error!(error = %e, folder = %old.display(), "repository not put back");
                }
            }
            return Err(other(e));
        }
        if let Err(e) = self.clear(&old) {
            tracing::warn!(error = ?e, "the replaced repository was not removed");
        }
        Ok(())
    }

    /// Puts back what `arrived` had set aside when the application ended in the middle of it.
    pub(super) fn put_back(folder: &Path) {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        for old in entries.map(|e| e.path()) {
            let place = old.with_extension("");
            if old.extension().is_some_and(|e| e == OLD) && !place.exists() {
                if let Err(e) = storage::rename(&old, &place) {
                    tracing::error!(error = %e, folder = %old.display(), "repository not put back");
                }
            }
        }
    }

    /// The project file of a version as it is written to the disk: whole, with its import, and with the time of the
    /// version, so that the application can tell it from a newer state.
    pub fn file_of(&self, project: &str, version: &str) -> Done<(String, String)> {
        let repo = self.repo(project)?;
        let id = repo.id(version)?;
        let mut value = parse(&repo.content(id)?.ok_or(Problem::NoProject)?)?;
        let at = repo.version(id)?.at;
        if let Some(fields) = value.as_object_mut() {
            fields.insert("savedAt".into(), at.clone().into());
        }
        let name = project::text(&value, "name");
        let day = at.get(..10).unwrap_or_default();
        let name = format!("{name} {day} {}", version.get(..7).unwrap_or(version));
        Ok((name, project::write(&value).map_err(Problem::Other)?))
    }
}
