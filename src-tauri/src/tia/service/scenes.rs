//! Scenes: shown, waiting and taken.

use super::*;

/// A scene of a client that the window does not have yet.
#[derive(Debug, Clone)]
pub(super) struct Waiting {
    /// The states of the window that it follows on.
    pub(super) from: Vec<String>,
    texts: Texts,
    pub(super) client: String,
    /// The window has it; what it hands over next is newer.
    taken: bool,
}

/// The scene of a project as the clients see it.
#[derive(Debug, Clone)]
pub struct Scene {
    pub texts: Texts,
    pub waiting: bool,
}

/// What the window is told about a scene that waits for it.
#[derive(Debug, Clone, Serialize)]
pub struct Offered {
    pub to: String,
    pub client: String,
    /// The user has changed something in the meantime, so they decide.
    pub conflict: bool,
    pub texts: Texts,
}

/// More projects are never changed at the same time; nothing that waits is dropped.
const MAX_WAITING: usize = 8;
impl TiaService {
    // -- the scene: the machines around the CPU and the drawing of them ------------------

    /// What the window has handed over: the project and its scene.
    fn shown_scene(&self) -> Option<(String, Texts)> {
        let id = self.project.read().as_ref().map(|p| p.id.clone())?;
        let text = |key| self.note(key).unwrap_or_default();
        Some((
            id,
            Texts {
                plant: text("s7:plant"),
                hmi: text("s7:hmi"),
            },
        ))
    }

    /// Forgets a scene as soon as the project of the window has it, or a newer one.
    pub(super) fn settle(&self) {
        let Some((id, texts)) = self.shown_scene() else {
            return;
        };
        let now = texts.revision();
        let mut scenes = self.scenes.lock();
        let done = |w: &Waiting| w.texts.revision() == now || w.taken && !w.from.contains(&now);
        if scenes.get(&id).is_some_and(done) {
            scenes.remove(&id);
        }
    }

    /// The scene of the open project, with the changes that the window has not seen yet.
    pub fn scene(&self) -> Option<Scene> {
        let (project, texts) = self.shown_scene()?;
        let waiting = self.scenes.lock().get(&project).map(|w| w.texts.clone());
        Some(Scene {
            waiting: waiting.is_some(),
            texts: waiting.unwrap_or(texts),
        })
    }

    /// Keeps a scene of a client for the window, if it follows on the one that is there.
    pub fn offer_scene(&self, base: &str, texts: Texts, client: &str) -> Result<(), String> {
        let (id, shown) = self
            .shown_scene()
            .ok_or("NO_PROJECT: no project is open in the window")?;
        let mut scenes = self.scenes.lock();
        if scenes.len() >= MAX_WAITING && !scenes.contains_key(&id) {
            return Err("SCENE_WAITING: too many projects wait for the window".into());
        }
        let old = scenes.get(&id);
        let there = old.map_or_else(|| shown.revision(), |w| w.texts.revision());
        if there != base {
            return Err(format!("SCENE_CHANGED: the revision is {there} now"));
        }
        let mut from = old.map(|w| w.from.clone()).unwrap_or_default();
        from.push(there);
        // The oldest states are gone from every window by now.
        let many = from.len().saturating_sub(200);
        from.drain(..many);
        let one = Waiting {
            from,
            texts,
            client: client.into(),
            taken: false,
        };
        scenes.insert(id, one);
        Ok(())
    }

    /// Projects with a scene that the window should take up, and its revision.
    pub fn waiting_scenes(&self) -> Vec<(String, String)> {
        let scenes = self.scenes.lock();
        let open = scenes.iter().filter(|(_, w)| !w.taken);
        open.map(|(id, w)| (id.clone(), w.texts.revision()))
            .collect()
    }

    /// The scene that waits for a project whose window shows `mine`.
    pub fn offered_scene(&self, project: &str, mine: &Texts) -> Option<Offered> {
        let mine = mine.revision();
        let scenes = self.scenes.lock();
        let w = scenes.get(project).filter(|w| !w.taken)?;
        let to = w.texts.revision();
        (to != mine).then(|| Offered {
            conflict: !w.from.contains(&mine),
            to,
            client: w.client.clone(),
            texts: w.texts.clone(),
        })
    }

    /// The window has taken a scene up, or the user does not want it. A newer one stays.
    pub fn close_scene(&self, project: &str, to: &str, taken: bool) -> bool {
        let mut scenes = self.scenes.lock();
        let Some(w) = scenes.get_mut(project).filter(|w| w.texts.revision() == to) else {
            return false;
        };
        w.taken = taken;
        if !taken {
            scenes.remove(project);
        }
        true
    }
}
