//! Changes of the user in a read project.

use super::*;

/// A block as the editor hands it over; without an id it is a new one.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Draft {
    pub id: Option<usize>,
    pub cpu: usize,
    pub kind: String,
    pub name: String,
    pub group: String,
    pub class: String,
    pub number: u32,
    pub language: String,
    pub body: Body,
}
impl Mirror {
    /// Puts an edited or a new block into the project, and says which one it is.
    pub fn edit(&mut self, draft: Draft) -> Result<usize, String> {
        let name = draft.name.trim().to_string();
        if name.is_empty() || name.chars().count() > 125 || name.contains('"') {
            return Err(format!("BAD_NAME: {name}"));
        }
        let next = self.items().map(|i| i.id).max().unwrap_or_default() + 1;
        let cpu = match draft.id {
            Some(id) => self
                .cpus
                .iter_mut()
                .find(|c| c.items.iter().any(|i| i.id == id)),
            None => self.cpus.get_mut(draft.cpu),
        };
        let cpu = cpu.ok_or("NO_BLOCK: there is no such block")?;
        let twin = |i: &&Item| {
            let named = matches!(i.kind.as_str(), "block" | "system" | "type");
            Some(i.id) != draft.id && named && i.name.eq_ignore_ascii_case(&name)
        };
        if cpu.items.iter().any(|i| twin(&i)) {
            return Err(format!("NAME_TAKEN: {name}"));
        }
        if let Some(id) = draft.id {
            let item = cpu.items.iter_mut().find(|i| i.id == id);
            let item = item.ok_or("NO_BLOCK: there is no such block")?;
            let old = item.body.take();
            if item.protected || !matches!(item.kind.as_str(), "block" | "type" | "tags") {
                item.body = old;
                return Err(format!("READ_ONLY: {}", item.name));
            }
            if !item.edited {
                // Also a block whose code did not come along belongs to TIA Portal.
                item.original = Some(Box::new(old.unwrap_or_default()));
            }
            // The name of a block of TIA Portal stays: everything that calls it knows it.
            if item.original.is_none() {
                (item.name, item.number) = (name, draft.number);
            }
            item.edited = true;
            item.error.clear();
            item.body = Some(draft.body);
            return Ok(id);
        }
        let number = match draft.number {
            0 => {
                let same = |i: &&Item| short(&i.class) == short(&draft.class);
                cpu.items
                    .iter()
                    .filter(same)
                    .map(|i| i.number)
                    .max()
                    .unwrap_or(0)
                    + 1
            }
            n => n,
        };
        cpu.items.push(Item {
            id: next,
            kind: if draft.kind.is_empty() {
                "block".into()
            } else {
                draft.kind
            },
            name,
            group: draft.group,
            class: draft.class,
            number,
            language: draft.language,
            edited: true,
            body: Some(draft.body),
            ..Item::default()
        });
        Ok(next)
    }

    /// Takes the changes of a block back; one that was made here goes away.
    pub fn revert(&mut self, id: usize) -> Result<(), String> {
        for cpu in &mut self.cpus {
            let Some(at) = cpu.items.iter().position(|i| i.id == id && i.edited) else {
                continue;
            };
            match cpu
                .items
                .get_mut(at)
                .and_then(|i| Some((i.original.take()?, i)))
            {
                Some((original, item)) => {
                    item.body = Some(*original);
                    item.edited = false;
                }
                None => {
                    cpu.items.remove(at);
                }
            }
            return Ok(());
        }
        Err("NO_BLOCK: there is no such block".into())
    }

    /// Puts a new table in the place of the old one; the state to compare with stays.
    pub fn put(&mut self, table: Table) {
        match self.tables.iter_mut().find(|t| t.key == table.key) {
            Some(old) => {
                let base = old.base.take();
                *old = Table { base, ..table };
            }
            None => self.tables.push(table),
        }
    }

    /// Everything but the bodies.
    pub fn index(&self) -> Mirror {
        let light = |items: &[Item]| -> Vec<Item> {
            let all = items.iter().map(|i| Item {
                id: i.id,
                kind: i.kind.clone(),
                name: i.name.clone(),
                group: i.group.clone(),
                class: i.class.clone(),
                number: i.number,
                language: i.language.clone(),
                protected: i.protected,
                error: i.error.clone(),
                edited: i.edited,
                made: i.edited && i.original.is_none(),
                ..Item::default()
            });
            all.collect()
        };
        let cpu = |cpu: &MirrorCpu| MirrorCpu {
            items: light(&cpu.items),
            name: cpu.name.clone(),
            r#type: cpu.r#type.clone(),
            order: cpu.order.clone(),
            messages: cpu.messages.clone(),
        };
        let panel = |panel: &Panel| Panel {
            items: light(&panel.items),
            name: panel.name.clone(),
            device: panel.device.clone(),
        };
        Mirror {
            format: self.format,
            name: self.name.clone(),
            path: self.path.clone(),
            read_at: self.read_at.clone(),
            subnets: self.subnets.clone(),
            devices: self.devices.clone(),
            cpus: self.cpus.iter().map(cpu).collect(),
            panels: self.panels.iter().map(panel).collect(),
            languages: self.languages.clone(),
            tables: self.tables.iter().map(Table::info).collect(),
            gsd: Vec::new(),
        }
    }

    pub fn items(&self) -> impl Iterator<Item = &Item> {
        let panels = self.panels.iter().flat_map(|p| &p.items);
        self.cpus.iter().flat_map(|c| &c.items).chain(panels)
    }

    pub fn item(&self, id: usize) -> Option<&Item> {
        self.items().find(|i| i.id == id)
    }
}
