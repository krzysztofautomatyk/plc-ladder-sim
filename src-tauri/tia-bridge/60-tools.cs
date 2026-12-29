    // -- tools ------------------------------------------------------------------

    static Dictionary<string, object> Table(string key, string[] head, List<object> rows)
    {
        return Map("key", key, "head", head, "rows", rows);
    }

    static object Row(params string[] cells) { return cells; }

    static string last = "";

    /// One export of a large project is silent for many minutes. A sign of life every
    /// minute keeps the application waiting, but not for ever.
    static IDisposable Alive()
    {
        var left = 90;
        return new System.Threading.Timer(_ => { if (left-- > 0) Stage(last); }, null, 60000, 60000);
    }

    /// Several things at once, because opening a project takes the longest. One that
    /// fails does not stop the others.
    object Tools(ProjectBase project)
    {
        var tables = new List<object>();
        var files = new List<object>();
        var notes = new List<object>();
        var cpus = Cpus(project);
        Action<string, Action> step = (what, work) =>
        {
            var wanted = request.ContainsKey("what") ? ((System.Collections.IEnumerable)request["what"]).Cast<object>() : new object[0];
            if (!wanted.Any(w => (string)w == what)) return;
            Check();
            Stage("tool " + what);
            try { using (Alive()) work(); }
            catch (Refusal) { throw; }
            catch (Exception e)
            {
                if (e is TargetInvocationException && e.InnerException != null) e = e.InnerException;
                notes.Add(Map("what", what, "text", e.Message.Trim()));
            }
        };
        Func<string, FileInfo> file = name =>
        {
            var path = Path.Combine(Text("folder"), name);
            if (File.Exists(path)) File.Delete(path);
            return new FileInfo(path);
        };
        Action<string, string, FileInfo> done = (what, cpu, f) =>
        {
            f.Refresh();
            if (f.Exists) files.Add(Map("what", what, "cpu", cpu, "file", f.Name));
            else notes.Add(Map("what", what, "text", "TIA Portal has written no file"));
        };
#if V18
        step("references", () => References(cpus, tables, notes));
#else
        step("references", () => { throw new Exception("cross-references need TIA Portal V18 or newer"); });
#endif
        step("sums", () => Sums(cpus, tables));
        step("safety", () => Safety(cpus, tables));
        step("technology", () => Technology(cpus, tables));
#if V18
        step("alarms", () =>
        {
            var languages = project.LanguageSettings.ActiveLanguages.ToList();
            foreach (var cpu in cpus)
            {
                var texts = cpu.Software.GetService<Siemens.Engineering.SW.Alarm.PlcAlarmTextProvider>();
                if (texts != null)
                {
                    var f = file("alarms-" + files.Count + ".xlsx");
                    // A program without alarms is refused, but it can still have text lists.
                    try
                    {
                        texts.ExportInstanceTextsToXlsx(f, languages, Siemens.Engineering.SW.Alarm.PlcAlarmTextXlsxExportOption.All);
                        done("alarms", cpu.Name, f);
                    }
                    catch (EngineeringException e) { notes.Add(Map("what", "alarms", "text", e.Message.Trim())); }
                }
                var lists = cpu.Software.GetService<Siemens.Engineering.SW.Alarm.PlcAlarmTextListProvider>();
                if (lists != null)
                {
                    var f = file("textlists-" + files.Count + ".xlsx");
                    lists.ExportToXlsx(f);
                    done("textlists", cpu.Name, f);
                }
            }
        });
#else
        step("alarms", () => { throw new Exception("alarm texts need TIA Portal V18 or newer"); });
#endif
        step("aml", () =>
        {
            var cax = ((IEngineeringServiceProvider)project).GetService<Siemens.Engineering.Cax.CaxProvider>();
            if (cax == null) throw new Exception("this project offers no CAx export");
            var f = file("project.aml");
            var log = file("project-aml.log");
            cax.Export(project, f, log);
            done("aml", "", f);
            if (File.Exists(log.FullName)) done("aml-log", "", log);
        });
        step("texts", () =>
        {
            var from = project.LanguageSettings.ReferenceLanguage ?? project.LanguageSettings.EditingLanguage;
            foreach (var to in project.LanguageSettings.ActiveLanguages)
            {
                if (to.Culture.Name == from.Culture.Name) continue;
                // Each language of a large project takes many minutes.
                if (Text("language") != "" && to.Culture.Name != Text("language")) continue;
                Check();
                Stage("texts " + to.Culture.Name);
                var f = file("texts-" + to.Culture.Name + ".xlsx");
                project.ExportProjectTexts(f, from.Culture, to.Culture);
                done("texts", from.Culture.Name + " - " + to.Culture.Name, f);
            }
        });
        step("archive", () =>
        {
            var own = project as Project;
            if (own == null) throw new Exception("a multiuser session cannot be archived");
            if (own.IsModified) throw new Exception("the project has changes that are not saved");
            var name = "project.zap" + Text("version");
            own.Archive(new DirectoryInfo(Text("folder")), name, ProjectArchivationMode.Compressed);
            done("archive", "", new FileInfo(Path.Combine(Text("folder"), name)));
        });
        return Map("tables", tables, "files", files, "notes", notes);
    }

#if V18
    static void EachSource(IEnumerable<Siemens.Engineering.CrossReference.SourceObject> sources, string above,
        Action<Siemens.Engineering.CrossReference.SourceObject, string> work)
    {
        foreach (var source in sources)
        {
            // A member is mostly told with its block already: "DB".Member.
            var name = above == "" || source.Name.StartsWith("\"", StringComparison.Ordinal) ? source.Name : above + "." + source.Name;
            work(source, name);
            EachSource(source.Children, name, work);
        }
    }

    /// The block of a member, or the name itself.
    static string Root(string name)
    {
        if (!name.StartsWith("\"", StringComparison.Ordinal)) return name;
        var end = name.IndexOf('"', 1);
        return end < 0 ? name : name.Substring(1, end - 1);
    }

    /// Where TIA Portal itself says that something is used, and what is used nowhere.
    void References(List<Cpu> cpus, List<object> tables, List<object> notes)
    {
        var used = new List<object>();
        var unused = new List<string[]>();
        var roots = new HashSet<string>();
        foreach (var cpu in cpus)
        {
            var asked = new List<KeyValuePair<string, IEngineeringServiceProvider>>();
            foreach (var t in Tables(cpu.Software.TagTableGroup))
                asked.Add(new KeyValuePair<string, IEngineeringServiceProvider>(t.Name, t));
            foreach (var t in Types(cpu.Software.TypeGroup))
                asked.Add(new KeyValuePair<string, IEngineeringServiceProvider>(t.Name, t));
            foreach (var b in Blocks(cpu.Software.BlockGroup))
                asked.Add(new KeyValuePair<string, IEngineeringServiceProvider>(b.Name, b));
            var seen = 0;
            var without = 0;
            foreach (var one in asked)
            {
                Check();
                Stage("progress " + (++seen) + "/" + asked.Count + " references " + one.Key);
                var service = one.Value.GetService<Siemens.Engineering.CrossReference.CrossReferenceService>();
                if (service == null) { without++; continue; }
                var table = one.Value is PlcTagTable;
                try
                {
                    var none = service.GetCrossReferences(Siemens.Engineering.CrossReference.CrossReferenceFilter.UnusedObjects);
                    if (none != null)
                        foreach (var source in none.Sources)
                            unused.Add(new[] { source.Name, source.TypeName, source.Address, source.Path });
                    var all = service.GetCrossReferences(Siemens.Engineering.CrossReference.CrossReferenceFilter.ObjectsWithReferences);
                    if (all == null) continue;
                    EachSource(all.Sources, "", (source, name) =>
                    {
                        foreach (var other in source.References)
                            foreach (var at in other.Locations)
                                if (at.ReferenceType == Siemens.Engineering.CrossReference.ReferenceType.UsedBy)
                                {
                                    used.Add(Row(name, source.Address, other.Name, at.ReferenceLocation, at.Access.ToString(), other.TypeName));
                                    roots.Add(Root(name));
                                }
                    });
                }
                catch (EngineeringException e) { notes.Add(Map("what", "references", "text", one.Key + ": " + e.Message.Trim())); }
            }
            if (without > 0) notes.Add(Map("what", "references", "text", cpu.Name + ": " + without + " objects have no cross-references"));
        }
        tables.Add(Table("references", new[] { "Object", "Address", "Used in", "Place", "Access", "Type" }, used));
        // TIA Portal also names blocks of which only a member or an instance is used, and
        // organization blocks, which nobody calls.
        var nowhere = unused.Where(r => !roots.Contains(Root(r[0])) && !r[2].StartsWith("%OB", StringComparison.Ordinal));
        tables.Add(Table("unused", new[] { "Object", "Type", "Address", "Path" }, nowhere.Cast<object>().ToList()));
    }

#endif

    /// Fingerprints change with the content of a block, whoever changed it and whenever.
    void Sums(List<Cpu> cpus, List<object> tables)
    {
        var rows = new List<object>();
        foreach (var cpu in cpus)
        {
            var whole = cpu.Software.GetService<PlcChecksumProvider>();
            // It is empty as long as the program is not compiled as a whole.
            if (whole != null && !string.IsNullOrEmpty(whole.Software)) rows.Add(Row(cpu.Name, "PLC", "Software", whole.Software ?? ""));
            var all = Blocks(cpu.Software.BlockGroup).Select(b => new { b.Name, Kind = KindOf(b), Item = (IEngineeringServiceProvider)b })
                .Concat(Types(cpu.Software.TypeGroup).Select(t => new { t.Name, Kind = "UDT", Item = (IEngineeringServiceProvider)t })).ToList();
            var seen = 0;
            foreach (var one in all)
            {
                Check();
                Stage("progress " + (++seen) + "/" + all.Count + " sums " + one.Name);
                var service = one.Item.GetService<FingerprintProvider>();
                if (service == null) continue;
                try
                {
                    foreach (var f in service.GetFingerprints()) rows.Add(Row(one.Name, one.Kind, f.Id.ToString(), f.Value ?? ""));
                }
                // A block that is not compiled has none.
                catch (EngineeringException e) { rows.Add(Row(one.Name, one.Kind, "-", e.Message.Trim())); }
            }
        }
        tables.Add(Table("sums", new[] { "Object", "Type", "Part", "Value" }, rows));
    }

    static string KindOf(PlcBlock b)
    {
        var name = b.GetType().Name;
        return (name.EndsWith("DB", StringComparison.Ordinal) ? "DB" : name) + b.Number;
    }

    /// What can be read without the password of the safety program.
    void Safety(List<Cpu> cpus, List<object> tables)
    {
        var rows = new List<object>();
        foreach (var cpu in cpus)
        {
            var admin = cpu.Item.GetService<Siemens.Engineering.Safety.SafetyAdministration>();
            if (admin != null)
            {
                rows.Add(Row(cpu.Name, "Password", admin.IsSafetyOfflineProgramPasswordSet ? "set" : "not set"));
                try
                {
                    var settings = admin.Settings;
                    rows.Add(Row(cpu.Name, "System version", settings.SafetySystemVersion == null ? "" : settings.SafetySystemVersion.Value));
                    rows.Add(Row(cpu.Name, "Change history", settings.ActivationOfFChangeHistory ? "on" : "off"));
                    rows.Add(Row(cpu.Name, "Safety mode can be disabled", settings.SafetyModeCanBeDisabled ? "yes" : "no"));
                    // Openness does not tell the unit of the times, so they stand as they come.
                    foreach (var g in admin.RuntimeGroups)
                    {
                        rows.Add(Row(g.Name, "Runtime group", g.FOBName + " > " + g.MainSafetyBlockName));
                        rows.Add(Row(g.Name, "Maximum cycle time", g.MaximumCycleTime.ToString()));
                        rows.Add(Row(g.Name, "Warn cycle time", g.WarnCycleTime.ToString()));
                    }
                }
                catch (EngineeringException e) { rows.Add(Row(cpu.Name, "Settings", e.Message.Trim())); }
            }
            var all = Blocks(cpu.Software.BlockGroup).ToList();
            foreach (var b in all)
            {
                Check();
                var service = b.GetService<Siemens.Engineering.Safety.SafetySignatureProvider>();
                if (service == null) continue;
                try
                {
                    foreach (var one in service.Signatures) rows.Add(Row(b.Name, KindOf(b) + " " + one.Type, one.Value.ToString("X8")));
                }
                catch (EngineeringException e) { rows.Add(Row(b.Name, KindOf(b), e.Message.Trim())); }
            }
        }
        tables.Add(Table("safety", new[] { "Object", "What", "Value" }, rows));
    }

    void Technology(List<Cpu> cpus, List<object> tables)
    {
        var rows = new List<object>();
        Action<Siemens.Engineering.SW.TechnologicalObjects.TechnologicalInstanceDBGroup> look = null;
        look = group =>
        {
            foreach (var o in group.TechnologicalObjects)
            {
                Check();
                Stage("technology " + o.Name);
                foreach (var p in o.Parameters)
                {
                    object value = null;
                    try { value = p.Value; } catch (EngineeringException) { }
                    rows.Add(Row(o.Name, o.OfSystemLibElement + " V" + o.OfSystemLibVersion, p.Name, Plain(value)));
                }
            }
#if V19
            foreach (var g in group.Groups) look(g);
#endif
        };
        foreach (var cpu in cpus) look(cpu.Software.TechnologicalObjectGroup);
        tables.Add(Table("technology", new[] { "Object", "Type", "Parameter", "Value" }, rows));
    }

    /// Takes a file back into the open project. It is not saved: the user looks first.
    object Take(TiaPortal tia)
    {
        var project = Project(tia);
        var file = new FileInfo(Text("file"));
        var messages = new List<object>();
        Stage("take");
        if (Text("what") == "texts")
        {
            var result = project.ImportProjectTexts(file, false);
            messages.Add(Map("level", "info", "path", "", "text", result.State.ToString()));
        }
        else if (Text("what") == "aml")
        {
            var cax = ((IEngineeringServiceProvider)project).GetService<Siemens.Engineering.Cax.CaxProvider>();
            if (cax == null) throw new Refusal("SDK_ERROR", "this project offers no CAx import");
            var log = new FileInfo(Path.Combine(Text("folder"), "import.log"));
            // What is there already is never overwritten.
            var good = cax.Import(file, log, Siemens.Engineering.Cax.CaxImportOptions.MoveToParkingLot);
            var text = File.Exists(log.FullName) ? File.ReadAllText(log.FullName) : "";
            messages.Add(Map("level", good ? "info" : "error", "path", "", "text", text.Length > 4000 ? text.Substring(0, 4000) : text));
        }
        else throw new Refusal("BAD_REQUEST", "unknown file");
        return Map("messages", messages, "modified", project.IsModified);
    }

