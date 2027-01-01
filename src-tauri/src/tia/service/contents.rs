//! The read project: items, edits, pictures and alarms.

use super::*;

fn put(file: &std::path::Path, content: &[u8]) -> Outcome<()> {
    crate::storage::replace(file, content, false).map_err(|e| on_disk(std::io::Error::other(e)))
}

/// The import as it is kept, and its name: the sum of its content.
pub(crate) fn pack_archive(mirror: &Mirror) -> Outcome<(String, Vec<u8>)> {
    let text = serde_json::to_vec(mirror).map_err(strange)?;
    check_size(&text)?;
    let mut id = hex::encode(Sha256::digest(&text));
    id.truncate(32);
    let pack = || -> std::io::Result<Vec<u8>> {
        let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        packed.write_all(&text)?;
        packed.finish()
    };
    Ok((id, pack().map_err(on_disk)?))
}

impl TiaService {
    pub fn edit(&self, id: &str, draft: Draft) -> Outcome<(Archived, usize)> {
        self.nothing_offered(id)?;
        self.changed(id, false, |m| m.edit(draft))
    }

    /// Several blocks as one change: all of them, or none.
    pub fn edit_all(&self, id: &str, drafts: Vec<Draft>) -> Outcome<(Archived, Vec<usize>)> {
        self.nothing_offered(id)?;
        let mut items = Vec::new();
        let (archived, _) = self.changed(id, false, |m| {
            for draft in drafts {
                items.push(m.edit(draft)?);
            }
            items.first().copied().ok_or("NO_BLOCK: no block".into())
        })?;
        Ok((archived, items))
    }

    pub fn revert(&self, id: &str, item: usize) -> Outcome<(Archived, usize)> {
        self.nothing_offered(id)?;
        self.changed(id, false, |m| m.revert(item).map(|()| item))
    }

    pub fn table(&self, id: &str, key: &str) -> Outcome<Table> {
        let mirror = self.mirrored(id)?;
        let found = mirror.tables.iter().find(|t| t.key == key).cloned();
        found.ok_or_else(|| TiaError::new("NO_MIRROR", "there is no such table"))
    }

    /// Makes the present state of a table the one that later ones are compared with.
    pub fn set_base(&self, id: &str, key: &str) -> Outcome<Archived> {
        let mut mirror = Mirror::clone(self.mirrored(id)?.as_ref());
        let table = mirror.tables.iter_mut().find(|t| t.key == key);
        let table = table.ok_or_else(|| TiaError::new("NO_MIRROR", "there is no such table"))?;
        table.base = Some(Base {
            made_at: table.made_at.clone(),
            rows: table.rows.clone(),
        });
        self.keep(mirror)
    }

    /// Asks a reading to stop. TIA Portal ends the step that it is at, and nothing is kept.
    pub fn cancel(&self) -> bool {
        let folder = self.reading.lock().clone();
        folder.is_some_and(|f| std::fs::write(f.join("cancel"), b"").is_ok())
    }

    pub(crate) fn keep(&self, mirror: Mirror) -> Outcome<Archived> {
        let (id, packed) = pack_archive(&mirror)?;
        let folder = self.folder("tia-mirror")?;
        put(&folder.join(format!("{id}.json.gz")), &packed)?;
        let index = mirror.index();
        *self.mirror.lock() = Some((id.clone(), Arc::new(mirror)));
        Ok(Archived {
            id,
            mirror: index,
            changes: None,
        })
    }

    /// Adds the alarms of a workbook to a panel, or to the first one when none is named.
    pub fn add_alarms(&self, id: &str, panel: &str, data: &[u8]) -> Outcome<Archived> {
        let bad = |e: String| TiaError::new("BAD_FILE", e);
        let sheets = crate::xlsx::read(data).map_err(bad)?;
        let mut mirror = Mirror::clone(self.mirrored(id)?.as_ref());
        let culture = mirror.languages.first().cloned().unwrap_or_default();
        let tags = panel::alarms(&sheets, &culture);
        if tags.is_empty() {
            return Err(bad("there are no alarms with a trigger tag in it".into()));
        }
        let next = mirror.items().map(|i| i.id).max().unwrap_or_default() + 1;
        let place = mirror.panels.iter().position(|p| p.name == panel);
        let Some(target) = mirror.panels.get_mut(place.unwrap_or_default()) else {
            return Err(bad("the import has no panel".into()));
        };
        target.items.retain(|i| i.kind != "alarms");
        target.items.push(Item {
            id: next,
            kind: "alarms".into(),
            name: "HMI alarms".into(),
            body: Some(mirror::Body {
                tags,
                ..mirror::Body::default()
            }),
            ..Item::default()
        });
        self.keep(mirror)
    }

    pub fn search(&self, id: &str, wanted: &str, language: &str) -> Outcome<Vec<Hit>> {
        Ok(find::search(self.mirrored(id)?.as_ref(), wanted, language))
    }

    pub fn problems(&self, id: &str) -> Outcome<Vec<Problem>> {
        Ok(find::problems(self.mirrored(id)?.as_ref()))
    }

    pub fn on_panels(&self, id: &str, operand: &str) -> Outcome<Vec<Hit>> {
        let mirror = self.mirrored(id)?;
        let mut hits = find::on_panels(&mirror, operand);
        hits.extend(find::references(&mirror, operand));
        Ok(hits)
    }

    /// The tables of tags of all CPUs, for the addresses beside the operands.
    pub fn plc_tags(&self, id: &str) -> Outcome<Vec<Item>> {
        let mirror = self.mirrored(id)?;
        let all = mirror.cpus.iter().flat_map(|c| &c.items);
        Ok(all.filter(|i| i.kind == "tags").cloned().collect())
    }

    /// The file of an import as it is on the disk, for a project file.
    pub fn packed(&self, id: &str) -> Outcome<Vec<u8>> {
        self.mirrored(id)?;
        let path = self.folder("tia-mirror")?.join(format!("{id}.json.gz"));
        std::fs::read(path).map_err(on_disk)
    }

    /// Keeps an import that a project file has brought, if it is what its name says.
    pub fn adopt(&self, id: &str, packed: &[u8]) -> Outcome<()> {
        if self.mirrored(id).is_ok() {
            return Ok(());
        }
        let bad = |e: String| TiaError::new("NO_MIRROR", e);
        let (_, sum) = unpack(packed).map_err(bad)?;
        if id.len() != 32 || !sum.starts_with(id) {
            return Err(bad("the import in the file is damaged".into()));
        }
        let folder = self.folder("tia-mirror")?;
        put(&folder.join(format!("{id}.json.gz")), packed)
    }

    /// The GSD files of an import. One from before they were kept still has its project.
    pub(super) fn gsd(&self, id: &str) -> Outcome<Vec<Gsd>> {
        let mirror = self.mirrored(id)?;
        Ok(match mirror.gsd.is_empty() {
            true => gsd_files(&mirror),
            false => mirror.gsd.clone(),
        })
    }

    pub fn gsd_facts(&self, id: &str) -> Outcome<Vec<GsdFacts>> {
        Ok(self.gsd(id)?.iter().map(pictures::facts).collect())
    }

    pub fn gsd_contents(&self, id: &str) -> Outcome<Vec<(String, Vec<u8>)>> {
        Ok(pictures::contents(&self.gsd(id)?))
    }

    /// Drawings for types of devices, such as `SCALANCE X208 PRO` or `GSD:…/DAP/1`.
    pub fn pictures(&self, id: &str, models: &[String]) -> Outcome<BTreeMap<String, Picture>> {
        let gsd = self.gsd(id)?;
        let mut open = self.catalogue.lock();
        let catalogue = open.get_or_insert_with(|| {
            // The newest version that is installed draws best.
            let mut all = bridge::installations();
            all.sort_by_key(|i| std::cmp::Reverse(i.version));
            let portal = all.iter().find_map(|i| i.portal());
            Arc::new(Catalogue::read(portal.as_deref().unwrap_or(Path::new(""))))
        });
        let catalogue = Arc::clone(catalogue);
        drop(open);
        let one = |model: &String| {
            let picture = match pictures::gsd_name(model) {
                Some(_) => pictures::gsd_picture(&gsd, model),
                None => catalogue.find(model),
            };
            Some((model.clone(), picture?))
        };
        Ok(models.iter().filter_map(one).collect())
    }

    /// The list of everything that was read, without the contents of the blocks.
    pub(crate) fn mirrored(&self, id: &str) -> Outcome<Arc<Mirror>> {
        let mut open = self.mirror.lock();
        if let Some((known, mirror)) = open.as_ref() {
            if known == id {
                return Ok(Arc::clone(mirror));
            }
        }
        let gone = |e: String| TiaError::new("NO_MIRROR", e);
        if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(gone("this is no name of an imported project".into()));
        }
        let path = self.folder("tia-mirror")?.join(format!("{id}.json.gz"));
        let file = std::fs::File::open(path).map_err(|e| gone(e.to_string()))?;
        let (mirror, _) = unpack(file).map_err(gone)?;
        if mirror.format != mirror::FORMAT {
            return Err(gone("it was made by another version".into()));
        }
        let mirror = Arc::new(mirror);
        *open = Some((id.to_string(), Arc::clone(&mirror)));
        Ok(mirror)
    }

    pub fn mirror_index(&self, id: &str) -> Outcome<Mirror> {
        Ok(self.mirrored(id)?.index())
    }

    pub fn mirror_calls(&self, id: &str) -> Outcome<Vec<refs::Call>> {
        Ok(refs::calls(self.mirrored(id)?.as_ref()))
    }

    pub fn mirror_uses(
        &self,
        id: &str,
        operand: &str,
        inside: Option<usize>,
    ) -> Outcome<Vec<refs::Use>> {
        Ok(refs::uses(self.mirrored(id)?.as_ref(), operand, inside))
    }

    pub fn mirror_item(&self, id: &str, item: usize) -> Outcome<Item> {
        let mirror = self.mirrored(id)?;
        let found = mirror.item(item).cloned();
        found.ok_or_else(|| TiaError::new("NO_MIRROR", "there is no such block"))
    }
}
