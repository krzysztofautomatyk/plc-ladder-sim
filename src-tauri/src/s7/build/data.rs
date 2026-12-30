//! Data blocks, tags and start values.

use super::*;

impl<'a> Builder<'a> {
    // -----------------------------------------------------------------------
    // Data blocks and tags
    // -----------------------------------------------------------------------

    pub(super) fn block(&mut self, item: &Item, ty: TyId) {
        let mut bytes = self.template(ty);
        let mut retain = Vec::new();
        for section in item.body.iter().flat_map(|b| &b.sections) {
            self.starts(&mut bytes, 0, ty, &section.members);
            let s = self.program.types.structure(ty);
            for m in section.members.iter().filter(|m| m.retain) {
                if let Some(f) = s.and_then(|s| s.field(&m.name)) {
                    retain.push((f.off, self.program.types.info(f.ty).bits));
                }
            }
        }
        let area = BLOCKS + self.program.blocks.len() as u32;
        self.program.db_names.insert(item.name.to_lowercase(), area);
        self.program.db_numbers.insert(item.number, area);
        self.program.blocks.push(Block {
            name: item.name.clone(),
            number: item.number,
            ty,
            bytes,
            retain,
        });
    }

    pub(super) fn data(&mut self, item: &Item, met: &HashMap<String, String>) {
        let Some(body) = &item.body else {
            let key = item.name.to_lowercase();
            // An instance without contents is known by the box that it stands above.
            let ty = match met.get(&key) {
                Some(kind) => self.named(kind),
                None => self.opaque(&key),
            };
            if ty == 0 {
                return;
            }
            return self.block(item, ty);
        };
        let of = body
            .facts
            .get("InstanceOfName")
            .cloned()
            .unwrap_or_default();
        if !of.is_empty() {
            let known = self
                .project
                .items
                .get(&of.to_lowercase())
                .is_some_and(|i| i.body.is_some());
            let ty = self.named(&of);
            if known
                || self
                    .program
                    .types
                    .structure(ty)
                    .is_some_and(|s| !s.fields.is_empty())
            {
                return self.block(item, ty);
            }
        }
        let fields: Vec<Member> = match body.facts.get("ArrayDataType") {
            Some(of) => {
                let last = body
                    .facts
                    .get("ArrayLimitUpperBound")
                    .map_or("0", String::as_str);
                vec![Member {
                    name: "THIS".into(),
                    r#type: format!("Array[0..{last}] of {of}"),
                    ..Member::default()
                }]
            }
            None => body
                .sections
                .iter()
                .flat_map(|s| s.members.clone())
                .collect(),
        };
        let members: Vec<(Section, &Member)> =
            fields.iter().map(|m| (Section::Static, m)).collect();
        let (s, bits) = self
            .program
            .types
            .structure_of(&members, &[], &self.project);
        let ty = self.program.types.list.len() as TyId;
        self.program.types.list.push(types::Info {
            name: item.name.clone(),
            ty: Ty::Struct(s),
            bits,
        });
        self.block(item, ty);
    }

    /// A data block of the system: what is known of safe modules, and every member that
    /// the program names.
    fn opaque(&mut self, key: &str) -> TyId {
        let Some(names) = self.met.get(key).cloned() else {
            return 0;
        };
        let io = self.named("F_IO");
        let fields = self
            .program
            .types
            .structure(io)
            .map(|s| s.fields.clone())
            .unwrap_or_default();
        let known = names
            .iter()
            .all(|n| fields.iter().any(|f| f.name.eq_ignore_ascii_case(n)));
        if known {
            self.note("passivation", key, 0, 0);
            return io;
        }
        let members: Vec<Member> = names
            .iter()
            .map(|n| {
                let upper = n.to_uppercase();
                let number = upper.contains("_I_") || upper.starts_with("SUBI");
                let facts = upper == "F_SYSINFO";
                Member {
                    name: n.clone(),
                    r#type: if facts {
                        "F_SYSINFO"
                    } else if number {
                        "Int"
                    } else {
                        "Bool"
                    }
                    .into(),
                    ..Member::default()
                }
            })
            .collect();
        let fields: Vec<(Section, &Member)> =
            members.iter().map(|m| (Section::Static, m)).collect();
        let (s, bits) = self.program.types.structure_of(&fields, &[], &self.project);
        let ty = self.program.types.list.len() as TyId;
        self.program.types.list.push(types::Info {
            name: key.into(),
            ty: Ty::Struct(s),
            bits,
        });
        ty
    }

    pub(super) fn tags(&mut self, cpu: &MirrorCpu) {
        for item in cpu.items.iter().filter(|i| i.kind == "tags") {
            for t in item.body.iter().flat_map(|b| &b.tags) {
                let key = t.name.to_lowercase();
                if t.constant {
                    self.program.tags.insert(key, Tag::Const(t.address.clone()));
                    continue;
                }
                let ty = self.parse(&t.r#type, &[]);
                let tag = match address(&t.address) {
                    Some(Address::Bits { area, bit, .. }) => Tag::Var { ty, area, bit },
                    Some(Address::Timer(n)) => Tag::Timer(n),
                    Some(Address::Counter(n)) => Tag::Counter(n),
                    _ => continue,
                };
                self.program.tags.insert(key, tag);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Blocks with code
    // -----------------------------------------------------------------------

    pub(super) fn declare(&mut self, item: &Item) {
        let index = self.program.codes.len() as u32;
        let mut code = Code {
            name: item.name.clone(),
            item: item.id,
            class: item.class.clone(),
            number: item.number,
            empty: item.body.is_none(),
            ..Code::default()
        };
        let body = item.body.clone().unwrap_or_default();
        let own: Vec<Member> = body
            .sections
            .iter()
            .filter(|s| s.name == "Constant")
            .flat_map(|s| s.members.clone())
            .collect();
        if item.class == "FB" {
            code.inst = self.named(&item.name);
        }
        for section in &body.sections {
            if section.name == "Constant" || section.name == "Temp" {
                continue;
            }
            for m in &section.members {
                let held = self
                    .program
                    .types
                    .structure(code.inst)
                    .and_then(|s| s.field(&m.name));
                let (off, ty) = match held {
                    Some(f) => (f.off, f.ty),
                    None => (0, self.parse(&m.r#type, &own)),
                };
                let info = self.program.types.info(ty);
                if matches!(info.ty, Ty::Void) {
                    continue;
                }
                let value = matches!(info.ty, Ty::El(_));
                let fb = item.class == "FB";
                let how = match (fb, value) {
                    (true, _) if section.name == "Static" || section.name == "Base" => continue,
                    (true, true) => How::Slot(Slot::Inst(off)),
                    (true, false) if section.name != "InOut" && !matches!(info.ty, Ty::Pointer) => {
                        How::Slot(Slot::Inst(off))
                    }
                    (false, true) => How::Slot(Slot::Local(room(&mut code.local, info))),
                    _ => {
                        code.refs += 1;
                        How::Ref(code.refs - 1)
                    }
                };
                code.params.push(Param {
                    name: m.name.clone(),
                    section: section.name.clone(),
                    ty,
                    how,
                });
            }
        }
        self.standard.push(
            body.facts
                .get("MemoryLayout")
                .is_some_and(|l| l == "Standard"),
        );
        self.program
            .code_names
            .insert(item.name.to_lowercase(), index);
        self.program.codes.push(code);
    }

    /// A block that TIA Portal did not hand out still calls what the cross-references say.
    pub(super) fn restore(&mut self, mirror: &Mirror) {
        let table = mirror.tables.iter().find(|t| t.key == "references");
        let empty: Vec<u32> = (0..self.program.codes.len() as u32)
            .filter(|i| self.program.codes.get(*i as usize).is_some_and(|c| c.empty))
            .collect();
        for index in empty {
            let Some(name) = self
                .program
                .codes
                .get(index as usize)
                .map(|c| c.name.clone())
            else {
                continue;
            };
            let mut calls: Vec<(u32, u32)> = Vec::new();
            for row in table.iter().flat_map(|t| &t.rows) {
                let [object, _, user, place, access, ..] = row.as_slice() else {
                    continue;
                };
                if *user != name || access != "Call" {
                    continue;
                }
                let net = place.split("NW").nth(1).map(|n| {
                    let end = n.find(|c: char| !c.is_ascii_digit()).unwrap_or(n.len());
                    n.get(..end).and_then(|n| n.parse().ok()).unwrap_or(0)
                });
                let target = self
                    .program
                    .code_names
                    .get(&object.trim_matches('"').to_lowercase());
                // Without its code nobody knows what a call hands over.
                let plain = target.filter(|t| {
                    let code = self.program.codes.get(**t as usize);
                    code.is_some_and(|c| c.params.is_empty() && (c.class == "FC" || c.empty))
                });
                if let Some(target) = plain {
                    calls.push((net.unwrap_or(0), *target));
                }
            }
            calls.sort_unstable();
            calls.dedup();
            let body = calls.iter().enumerate().map(|(site, (net, code))| {
                S::Eval(E::Call(Box::new(Call {
                    code: *code,
                    site: site as u32,
                    net: *net,
                    inst: None,
                    ins: vec![],
                    outs: vec![],
                    ret: None,
                })))
            });
            let body: Vec<S> = body.collect();
            if let Some(code) = self.program.codes.get_mut(index as usize) {
                code.calls = body.len() as u32;
                code.body = body;
            }
        }
        self.safety_start();
    }

    /// The organization block of the safety program has not even references. It does one
    /// thing: it calls the main safety block, which nobody else calls.
    fn safety_start(&mut self) {
        let codes = &self.program.codes;
        let called: BTreeSet<u32> = codes
            .iter()
            .flat_map(|c| &c.body)
            .filter_map(|s| {
                if let S::Eval(E::Call(call)) = s {
                    Some(call.code)
                } else {
                    None
                }
            })
            .collect();
        let main: Vec<u32> = (0u32..)
            .zip(codes)
            .filter(|(i, c)| {
                c.empty && c.class != "OB" && !c.body.is_empty() && !called.contains(i)
            })
            .map(|(i, _)| i)
            .collect();
        let start = codes
            .iter()
            .position(|c| c.empty && c.class == "OB" && c.body.is_empty());
        let Some(ob) = start.and_then(|i| self.program.codes.get_mut(i)) else {
            return;
        };
        ob.calls = main.len() as u32;
        ob.body = (0u32..)
            .zip(main)
            .map(|(site, code)| {
                S::Eval(E::Call(Box::new(Call {
                    code,
                    site,
                    net: 1,
                    inst: None,
                    ins: vec![],
                    outs: vec![],
                    ret: None,
                })))
            })
            .collect();
    }
}
