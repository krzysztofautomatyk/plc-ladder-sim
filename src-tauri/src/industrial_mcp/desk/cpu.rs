//! The simulated CPU of Siemens for a client.

use super::*;

impl Workshop {
    pub fn s7_status(&self) -> Value {
        let s = self.s7.status();
        let notes = self.s7.notes();
        let plant = self.s7.machines().map(|(plan, picture, problems)| {
            let track = |n: usize| plan.tracks.get(n).map_or("", |t| t.name.as_str());
            let drives = plan.drives.iter().zip(&picture.drives).filter_map(|(d, m)| {
                let m = m.as_ref()?;
                let state = serde_json::to_value(m.state).unwrap_or_default();
                Some(json!({
                    "name": clean_text(&d.name, 200),
                    "state": state.as_str().unwrap_or_default(),
                    "speed": m.speed, "setpoint": m.setpoint,
                    "control": format!("{:04X}", m.control), "status": format!("{:04X}", m.status),
                }))
            });
            let carriers = plan.carriers.iter().zip(&picture.carriers);
            let carriers = carriers.filter_map(|(c, place)| {
                let (t, at) = place.as_ref()?;
                Some(json!({"name": clean_text(&c.name, 200),
                        "track": clean_text(track(*t), 200), "at": at}))
            });
            let tracks = plan
                .tracks
                .iter()
                .map(|t| json!({"name": clean_text(&t.name, 200), "length": t.length}));
            let problems = problems.iter().map(problem);
            json!({
                "name": clean_text(&plan.name, 200),
                "drives": drives.collect::<Vec<_>>(),
                "tracks": tracks.collect::<Vec<_>>(),
                "carriers": carriers.collect::<Vec<_>>(),
                "problems": problems.collect::<Vec<_>>(),
            })
        });
        let forced = s.forces.iter().take(MAX_READ);
        json!({
            "status": s7_state(self),
            "scanUs": s.scan_us, "scanUsMax": s.scan_us_max,
            "events": events(s.events.iter()),
            "forced": forced.map(|(name, value)| json!({
                "name": clean_text(name, MAX_NAME), "value": short(value),
            })).collect::<Vec<_>>(),
            "notesTotal": notes.len(),
            "notes": notes.iter().take(MAX_LINES).map(|n| json!({
                "kind": clean_text(&n.kind, 32), "text": short(&n.text), "id": n.item,
                "network": n.network,
            })).collect::<Vec<_>>(),
            "plant": plant,
        })
    }

    pub fn s7_read(&self, args: &NamesArgs) -> Value {
        let mut names = Vec::new();
        let mut unknown = Vec::new();
        let mut cut = false;
        let mut error = None;
        for name in args.names.iter().take(MAX_READ) {
            // One more than fits tells whether something is left out.
            let room = (MAX_READ + 1).saturating_sub(names.len());
            match self.s7.names(name, room) {
                Ok(found) if found.is_empty() && room > 0 => {
                    unknown.push(clean_text(name, MAX_NAME));
                }
                Ok(found) => names.extend(found),
                Err(e) => error = Some(told(&e)),
            }
        }
        if names.len() > MAX_READ {
            names.truncate(MAX_READ);
            cut = true;
        }
        let read = self.s7.read(&names).unwrap_or_default();
        let values = names.iter().zip(read).filter_map(|(name, r)| {
            let r = r?;
            Some(json!({
                "name": clean_text(name, MAX_NAME), "value": short(&r.value),
                "type": clean_text(&r.r#type, 200), "forced": r.forced,
            }))
        });
        let values: Vec<Value> = values.collect();
        let s = self.s7.status();
        json!({
            "error": error, "state": s.state, "nowMs": s.now_ms, "values": values,
            "unknown": unknown, "cutOff": cut || args.names.len() > MAX_READ,
        })
    }

    /// The position of a CPU by its name; the first one without a name.
    pub(crate) fn cpu_of(mirror: &Mirror, name: Option<&str>) -> Told<usize> {
        match name {
            None => Ok(0),
            Some(name) => mirror
                .cpus
                .iter()
                .position(|c| c.name.eq_ignore_ascii_case(name.trim()))
                .ok_or_else(|| "S7_NO_CPU: s7_list_items gives the CPUs".into()),
        }
    }

    /// The program of a CPU, and whether it is the one that the simulator has. What is
    /// loaded is not translated again.
    pub(crate) fn program_of(
        &self,
        id: &str,
        mirror: &Mirror,
        cpu: usize,
    ) -> Told<(Arc<Program>, bool)> {
        let source = mirror.cpus.get(cpu).ok_or("S7_NO_CPU: there is no CPU")?;
        let status = self.s7.status();
        let same = status.mirror == id && status.cpu == source.name;
        let known = self.s7.program().filter(|_| same);
        Ok(match known {
            Some(program) => (program, true),
            None => (Arc::new(crate::s7::build::build(mirror, source)), false),
        })
    }

    pub fn get_scene(&self, args: &SceneArgs) -> Value {
        let work = || -> Told<(String, bool, String)> {
            if args.part == ScenePart::Guide {
                return Ok((String::new(), false, include_str!("../scene.md").into()));
            }
            let found = self.tia.scene().ok_or(NO_PROJECT)?;
            let texts = &found.texts;
            let text = match args.part {
                ScenePart::Entries => {
                    let of = scene::entries(texts, &args.list, &args.screen)?;
                    let of: Vec<String> = of.iter().map(Value::to_string).collect();
                    format!("[{}]", of.join(",\n"))
                }
                ScenePart::Signals => {
                    let (_, mirror) = self.open_project()?;
                    let all = signals::inventory(&mirror, Self::cpu_of(&mirror, None)?);
                    let there = signals::placed(&texts.values()?.1);
                    let of = signals::select(&all, &args.filter, &there)?;
                    signals::told(&all, &of, &there)
                }
                _ => {
                    let count = |list: &str| Ok(scene::entries(texts, list, "")?.len());
                    let mut lists = serde_json::Map::new();
                    for (list, _) in scene::LISTS.iter().filter(|(l, _)| *l != "hmi.items") {
                        let n: Told<usize> = count(list);
                        lists.insert((*list).into(), json!(n?));
                    }
                    let (plant, hmi) = texts.values()?;
                    let all = scene::LIBRARY.iter();
                    let library = all.map(|s| {
                        json!({"id": s.id, "name": s.name, "w": s.w, "h": s.h, "params": s.params})
                    });
                    let own = json!({
                        "plantName": plant.get("name"), "hmiName": hmi.get("name"), "entries": lists,
                        "screens": scene::entries(texts, "hmi.screens", "")?,
                        "builtInSymbols": library.collect::<Vec<_>>(),
                    });
                    serde_json::to_string_pretty(&own).unwrap_or_default()
                }
            };
            Ok((texts.revision(), found.waiting, text))
        };
        match work() {
            Ok((revision, waiting, text)) => {
                let text = lines(&text);
                let total = text.chars().count();
                let page: String = text.chars().skip(args.offset).take(PAGE_CHARS).collect();
                let next = args.offset.saturating_add(PAGE_CHARS);
                json!({"error": null, "revision": revision, "waiting": waiting, "text": page,
                    "total": total, "nextOffset": (next < total).then_some(next)})
            }
            Err(e) => json!({"error": told(&e), "revision": "", "waiting": false, "text": "",
                "total": 0, "nextOffset": null}),
        }
    }

    pub(super) fn trial(&self, args: TestArgs) -> Told<trial::Outcome> {
        let cycle = args.cycle_ms;
        if cycle.is_some_and(|c| !(1..=1000).contains(&c)) {
            return Err("BAD_TEST: cycleMs must be 1 to 1000".into());
        }
        let from = match args.from {
            Begin::Present => {
                let mut twin = self.s7.twin()?;
                twin.cycle_ms = cycle.unwrap_or(twin.cycle_ms);
                From::Present(Box::new(twin))
            }
            Begin::StartValues => {
                let (id, mirror) = self.open_project()?;
                let cpu = Self::cpu_of(&mirror, args.cpu.as_deref())?;
                let (program, same) = self.program_of(&id, &mirror, cpu)?;
                let plan = match same {
                    true => self.s7.machines().map(|(plan, ..)| Plan::clone(&plan)),
                    false => self.saved_plan()?,
                };
                // As the window does: a big program needs its time.
                let blocks = program.codes.iter().filter(|c| !c.empty).count();
                let usual = if blocks > MANY_BLOCKS { 20 } else { 10 };
                From::Start(program, plan.map(Box::new), cycle.unwrap_or(usual))
            }
        };
        trial::run(from, args.steps, args.watch)
    }

    pub fn s7_test(&self, args: TestArgs) -> Value {
        let out = match self.trial(args) {
            Ok(out) => out,
            Err(e) => trial::Outcome {
                error: Some(e),
                ..trial::Outcome::default()
            },
        };
        let name = |n: &str| clean_text(n, MAX_NAME);
        let steps = out.steps.iter().map(|s| {
            let failed = s.failed.iter().map(|m| {
                json!({"name": name(&m.name), "expected": short(&m.expected),
                    "actual": short(&m.actual)})
            });
            let watch = s.watch.iter().map(|(n, v)| (name(n), json!(short(v))));
            let not_ready = s.not_ready.iter().map(|r| {
                let missing = r.missing.iter().take(MAX_LINES).map(|m| {
                    json!({"name": name(&m.name), "value": short(&m.value),
                        "wanted": short(&m.wanted), "choice": m.choice})
                });
                json!({"label": name(&r.label), "due": r.due,
                    "error": r.error.as_deref().map(told),
                    "missing": missing.collect::<Vec<_>>()})
            });
            json!({
                "step": s.step, "atMs": s.at_ms, "passed": s.passed,
                "failed": failed.collect::<Vec<_>>(),
                "watch": watch.collect::<serde_json::Map<_, _>>(),
                "notReady": not_ready.collect::<Vec<_>>(),
            })
        });
        let changes = out
            .changes
            .iter()
            .map(|c| json!({"atMs": c.at_ms, "name": name(&c.name), "value": short(&c.value)}));
        json!({
            "error": out.error.as_deref().map(told),
            "passed": out.passed,
            "lineRuns": out.line_runs,
            "steps": steps.collect::<Vec<_>>(),
            "changes": changes.collect::<Vec<_>>(),
            "events": events(out.events.iter()),
        })
    }
}
