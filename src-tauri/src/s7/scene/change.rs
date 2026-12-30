//! A scene changed entry by entry.

use super::*;

/// One list of the scene, and what changes in it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    /// `plant.links`, `hmi.items` ...
    pub list: String,
    /// The screen of `hmi.items`.
    #[serde(default)]
    pub screen: String,
    /// Empties the list first.
    #[serde(default)]
    pub clear: bool,
    #[serde(default)]
    pub put: Vec<Map<String, Value>>,
    #[serde(default)]
    pub remove: Vec<String>,
    /// Groups of signals for `hmi.items`, named by what they have in common.
    #[serde(default)]
    pub fill: Vec<crate::s7::signals::Fill>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub plant_name: Option<String>,
    pub spacing: Option<f64>,
    pub hmi_name: Option<String>,
}

/// The lists that a client can read and change, and what tells their entries apart.
pub const LISTS: [(&str, &str); 13] = [
    ("plant.initial", "to"),
    ("plant.start", "to"),
    ("plant.links", "to"),
    ("plant.drives", "name"),
    ("plant.pulses", "to"),
    ("plant.tracks", "name"),
    ("plant.carriers", "name"),
    ("plant.controls", "to"),
    ("plant.ready", "label"),
    ("plant.sets", "id"),
    ("hmi.symbols", "id"),
    ("hmi.screens", "id"),
    ("hmi.items", "id"),
];

fn array<'a>(of: &'a mut Value, key: &str) -> Result<&'a mut Vec<Value>, String> {
    let of = of.as_object_mut().ok_or("BAD_SCENE: no object")?;
    let list = of.entry(key).or_insert_with(|| json!([]));
    list.as_array_mut()
        .ok_or_else(|| format!("BAD_SCENE: {key} is no list"))
}

fn is(entry: &Value, key: &str, wanted: &str) -> bool {
    entry.get(key).and_then(Value::as_str) == Some(wanted)
}

fn list_of<'a>(
    plant: &'a mut Value,
    hmi: &'a mut Value,
    list: &str,
    screen: &str,
) -> Result<(&'a mut Vec<Value>, &'static str), String> {
    let known = LISTS.iter().find(|(name, _)| *name == list);
    let (name, key) = *known.ok_or_else(|| {
        let all: Vec<&str> = LISTS.iter().map(|l| l.0).collect();
        format!("BAD_SCENE: list is one of {}", all.join(", "))
    })?;
    let entries = match name.split_once('.') {
        Some(("plant", own)) => array(plant, own)?,
        Some((_, "items")) => {
            let screens = array(hmi, "screens")?;
            let found = screens.iter_mut().find(|s| is(s, "id", screen));
            let found = found.ok_or_else(|| format!("BAD_SCENE: there is no screen {screen}"))?;
            array(found, "items")?
        }
        Some((_, own)) => array(hmi, own)?,
        None => return Err("BAD_SCENE: list".into()),
    };
    Ok((entries, key))
}

/// The entries of one list as they are saved. Screens come without their items.
pub fn entries(texts: &Texts, list: &str, screen: &str) -> Result<Vec<Value>, String> {
    let (mut plant, mut hmi) = texts.values()?;
    let mut out = list_of(&mut plant, &mut hmi, list, screen)?.0.clone();
    if list == "hmi.screens" {
        for s in out.iter_mut().filter_map(Value::as_object_mut) {
            let n = s.remove("items").and_then(|i| Some(i.as_array()?.len()));
            s.insert("itemCount".into(), json!(n.unwrap_or(0)));
        }
    }
    Ok(out)
}

/// The scene with these changes, or the first mistake in them.
pub fn patch(
    old: &Texts,
    settings: &Settings,
    changes: &[Change],
) -> Result<(Texts, Plan, Hmi), String> {
    let (mut plant, mut hmi) = old.values()?;
    for (at, c) in changes.iter().enumerate() {
        let (entries, key) = list_of(&mut plant, &mut hmi, &c.list, &c.screen)
            .map_err(|e| format!("{e} (changes[{at}])"))?;
        // A screen that is put again keeps its items.
        let mut kept: HashMap<String, Value> = HashMap::new();
        if c.list == "hmi.screens" {
            for s in entries.iter() {
                if let (Some(id), Some(items)) = (s["id"].as_str(), s.get("items")) {
                    kept.insert(id.into(), items.clone());
                }
            }
        }
        if c.clear {
            entries.clear();
        }
        entries.retain(|e| !c.remove.iter().any(|gone| is(e, key, gone)));
        let mut fresh = HashSet::new();
        for new in &c.put {
            let id = new.get(key).and_then(Value::as_str).unwrap_or_default();
            if id.is_empty() {
                return Err(format!("BAD_SCENE: changes[{at}]: an entry has no {key}"));
            }
            let mut new = new.clone();
            if c.list == "hmi.screens" {
                new.remove("itemCount");
                if new.contains_key("items") {
                    return Err("BAD_SCENE: put the items of a screen with hmi.items".into());
                }
                let items = kept.get(id).cloned().unwrap_or_else(|| json!([]));
                new.insert("items".into(), items);
            }
            // The first one with this key takes the place of all older ones.
            let place = entries.iter().position(|e| is(e, key, id));
            match place.filter(|_| fresh.insert(id.to_string())) {
                Some(place) => {
                    entries.retain(|e| !is(e, key, id));
                    entries.insert(place.min(entries.len()), Value::Object(new));
                }
                None => entries.push(Value::Object(new)),
            }
        }
        if entries.len() > MAX_ENTRIES {
            return Err(format!(
                "BAD_SCENE: at most {MAX_ENTRIES} entries in a list"
            ));
        }
    }
    if let Some(name) = &settings.plant_name {
        put(&mut plant, "name", json!(name))?;
    }
    if let Some(spacing) = settings.spacing {
        put(&mut plant, "spacing", json!(spacing))?;
    }
    if let Some(name) = &settings.hmi_name {
        put(&mut hmi, "name", json!(name))?;
    }
    let bad = |part: &str, e: String| format!("BAD_SCENE: {part}: {e}");
    // Older versions do not know this list, so it is there only when it is needed.
    if let Some(all) = plant.as_object_mut() {
        if all.get("sets").is_some_and(|s| *s == json!([])) {
            all.remove("sets");
        }
    }
    let plan = Plan::deserialize(&plant).map_err(|e| bad("plant", e.to_string()))?;
    plan.limits().map_err(|e| bad("plant", e))?;
    let drawn = Hmi::read(&hmi).map_err(|e| bad("hmi", e))?;
    let text = |v: &Value| serde_json::to_string(v).map_err(|e| e.to_string());
    let used = |v: &Value, key: &str| v[key].as_array().is_some_and(|a| !a.is_empty());
    let new = Texts {
        plant: text(&plant)?,
        // A project without a drawing gets none by a change of its machines.
        hmi: match old.hmi.is_empty() && !used(&hmi, "screens") && !used(&hmi, "symbols") {
            true => String::new(),
            false => text(&hmi)?,
        },
    };
    room(&new)?;
    Ok((new, plan, drawn))
}

/// To write into a value that is no object would end the application.
fn put(into: &mut Value, key: &str, value: Value) -> Result<(), String> {
    let fields = into.as_object_mut();
    let fields = fields.ok_or("BAD_SCENE: the scene is no object")?;
    fields.insert(key.into(), value);
    Ok(())
}

/// What only the user decides stays theirs in the drawing of a client: groups that they have
/// approved, sets of values likewise, and what they have confirmed to be about safety. New
/// groups and sets are proposals.
pub fn of_client(old: &Texts, new: Texts) -> Result<Texts, String> {
    let (machines, before) = old.values()?;
    let (mut plant, mut after) = new.values()?;
    let mut approved: HashMap<(String, String), Value> = HashMap::new();
    let mut confirmed: HashSet<(String, String)> = HashSet::new();
    let word = |v: &Value, key: &str| v[key].as_str().unwrap_or_default().to_string();
    let all = |v: &Value, key: &str| v[key].as_array().cloned().unwrap_or_default();
    for s in all(&before, "screens") {
        for i in all(&s, "items") {
            for m in all(&i, "signals") {
                confirmed.insert((word(&m, "to"), word(&m, "confirmed")));
            }
            if word(&i, "kind") == "signals" && i.get("proposed") != Some(&json!(true)) {
                approved.insert((word(&s, "id"), word(&i, "id")), i);
            }
        }
    }
    let mut changed = false;
    for s in after
        .get_mut("screens")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        let screen = word(s, "id");
        for i in s["items"].as_array_mut().into_iter().flatten() {
            if i["kind"] != "signals" {
                continue;
            }
            for m in all(i, "signals") {
                let one = (word(&m, "to"), word(&m, "confirmed"));
                if !one.1.is_empty() && !confirmed.contains(&one) {
                    return Err(format!(
                        "BAD_SCENE: {}: only the user confirms a safety signal in the window",
                        one.0
                    ));
                }
            }
            match approved.remove(&(screen.clone(), word(i, "id"))) {
                Some(own) if own == *i => {}
                Some(_) => return Err(theirs(&word(i, "id"))),
                None => {
                    changed |= i["proposed"] != true;
                    i["proposed"] = json!(true);
                }
            }
        }
    }
    if let Some((_, id)) = approved.into_keys().next() {
        return Err(theirs(&id));
    }
    let mut own: HashMap<String, Value> = all(&machines, "sets")
        .into_iter()
        .filter(|s| s["proposed"] != true)
        .map(|s| (word(&s, "id"), s))
        .collect();
    let mut offered = false;
    let sets = plant.get_mut("sets").and_then(Value::as_array_mut);
    for s in sets.into_iter().flatten() {
        match own.remove(&word(s, "id")) {
            Some(own) if own == *s => {}
            Some(_) => return Err(theirs(&word(s, "id"))),
            None => {
                offered |= s["proposed"] != true;
                s["proposed"] = json!(true);
            }
        }
    }
    if let Some(id) = own.into_keys().min() {
        return Err(theirs(&id));
    }
    let new = Texts {
        hmi: if changed { after.to_string() } else { new.hmi },
        plant: if offered {
            plant.to_string()
        } else {
            new.plant
        },
    };
    room(&new)?;
    Ok(new)
}

fn theirs(id: &str) -> String {
    format!("BAD_SCENE: the user has approved {id}; leave it as it is, or ask them to take the approval back in the window")
}

fn room(texts: &Texts) -> Result<(), String> {
    if texts.plant.len() > MAX_PLANT || texts.hmi.len() > MAX_HMI {
        return Err(format!(
            "BAD_SCENE: at most {MAX_PLANT} bytes of the plant and {MAX_HMI} of the drawing"
        ));
    }
    Ok(())
}

/// Whether a scene from a file can be used, as strictly as one of a client. What does not
/// fit the program is another question; this is about what no program could use.
pub fn verify(texts: &Texts) -> Result<Option<Plan>, String> {
    room(texts)?;
    let bad = |part: &str, e: String| format!("BAD_SCENE: {part}: {e}");
    let plan = match texts.plant.is_empty() {
        true => None,
        false => Some(
            serde_json::from_str::<Plan>(&texts.plant).map_err(|e| bad("plant", e.to_string()))?,
        ),
    };
    if let Some(plan) = &plan {
        plan.limits().map_err(|e| bad("plant", e))?;
    }
    if !texts.hmi.is_empty() {
        let hmi = serde_json::from_str(&texts.hmi).map_err(|e| bad("hmi", e.to_string()))?;
        Hmi::read(&hmi).map_err(|e| bad("hmi", e))?;
    }
    Ok(plan)
}
