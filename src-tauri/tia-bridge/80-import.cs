    // -- files to TIA -------------------------------------------------------

    object Import(TiaPortal tia)
    {
        var project = Project(tia);
        var cpu = Chosen(project);
        if (OnlineStateOf(cpu.Item) == "online")
            throw new Refusal("CPU_ONLINE", "TIA Portal is online with this CPU; go offline first");
        return Transfer(tia, project, cpu);
    }

    object Transfer(TiaPortal tia, ProjectBase project, Cpu cpu)
    {
        var files = Entries("files");
        var plc = cpu.Software;
        var folder = Text("folder");
        var backup = Text("backup");
        var done = new List<object>();
        // TIA Portal exports only blocks that are compiled, and a new project never was.
        if (backup != "" && Blocks(plc.BlockGroup).Any(b => !b.IsConsistent
            && files.Any(f => Same(b.Name, (string)f["name"]))))
        {
            Stage("compile");
            plc.GetService<ICompilable>().Compile();
        }
        Stage("access");
        using (var access = tia.ExclusiveAccess("PLC Ladder Simulator: import"))
        {
            // Everything or nothing: an exception leaves the transaction without a commit.
            using (var all = access.Transaction(project, "PLC Ladder Simulator: import"))
            {
                // Before the first change: it makes the blocks that use it inconsistent, and TIA
                // Portal exports only consistent ones.
                if (backup != "")
                    foreach (var entry in files)
                    {
                        var old = Blocks(plc.BlockGroup).FirstOrDefault(b => Same(b.Name, (string)entry["name"]));
                        if (old != null) Backup(old, Path.Combine(backup, (string)entry["file"]));
                    }
                object groups;
                if (request.TryGetValue("groups", out groups) && groups != null)
                    foreach (string path in (System.Collections.IEnumerable)groups) Folder(plc.BlockGroup, path);
                Stage("tags");
                foreach (var entry in Entries("tags")) done.Add(PutTag(plc, entry));
                foreach (var entry in files)
                {
                    var name = (string)entry["name"];
                    var file = new FileInfo(Path.Combine(folder, (string)entry["file"]));
                    if (access.IsCancellationRequested) throw new Refusal("CANCELLED", "cancelled in TIA Portal");
                    Stage("import " + name);
                    access.Text = "PLC Ladder Simulator: " + name;
                    var old = Blocks(plc.BlockGroup).FirstOrDefault(b => Same(b.Name, name));
                    // What the user agreed to replace, and nothing that came up since then.
                    if (old != null && !(bool)entry["replace"])
                        throw new Refusal("CONFLICT", name + " is already in the project");
                    // A block stays in the folder in which the user has put it.
                    var into = old == null
                        ? Folder(plc.BlockGroup, (string)entry["group"])
                        : (old.Parent as PlcBlockGroup ?? plc.BlockGroup);
                    try
                    {
                        into.Blocks.Import(file, old != null ? ImportOptions.Override : ImportOptions.None);
                    }
                    catch (EngineeringException e)
                    {
                        throw new Refusal("SDK_IMPORT_FAILED", name + ": " + e.Message.Trim());
                    }
                    done.Add(Map("name", name, "action", old != null ? "replaced" : "created"));
                }
                all.CommitOnDispose();
            }
        }
        Stage("compile");
        var messages = new List<object>();
        var result = plc.GetService<ICompilable>().Compile();
        Collect(result.Messages, "", messages);
        var saved = false;
        if (Flag("save") && result.ErrorCount == 0)
        {
            Stage("save");
            var whole = project as Project;
            if (whole != null) whole.Save();
            // A project of several people is saved through the session of the user.
            else tia.LocalSessions.First(s => (ProjectBase)s.Project == project).Save();
            saved = true;
        }
        return Map("objects", done, "errors", result.ErrorCount, "warnings", result.WarningCount,
            "messages", messages, "saved", saved, "project", project.Name, "cpu", cpu.Name);
    }

    static bool Same(string a, string b) { return string.Equals(a, b, StringComparison.OrdinalIgnoreCase); }

    List<Dictionary<string, object>> Entries(string key)
    {
        object list;
        if (!request.TryGetValue(key, out list) || list == null) return new List<Dictionary<string, object>>();
        return ((System.Collections.IEnumerable)list).Cast<Dictionary<string, object>>().ToList();
    }

    /// One tag at a time, so that the other tags of a table are never touched.
    object PutTag(PlcSoftware plc, Dictionary<string, object> entry)
    {
        var name = (string)entry["name"];
        var type = (string)entry["type"];
        var address = (string)entry["address"];
        var tag = Tables(plc.TagTableGroup).SelectMany(t => t.Tags).FirstOrDefault(t => Same(t.Name, name));
        var action = tag == null ? "created" : "replaced";
        try
        {
            if (tag == null)
            {
                var wanted = (string)entry["table"];
                var tables = Tables(plc.TagTableGroup).ToList();
                var table = wanted == "" ? tables.FirstOrDefault(t => t.IsDefault)
                    : tables.FirstOrDefault(t => Same(t.Name, wanted));
                table = table ?? plc.TagTableGroup.TagTables.Create(wanted == "" ? "PLC Sim" : wanted);
                tag = table.Tags.Create(name, type, address);
            }
            else if (!Same(tag.LogicalAddress, address) || !Same(tag.DataTypeName, type))
            {
                if (!(bool)entry["replace"]) throw new Refusal("CONFLICT", "the tag " + name + " is different");
                tag.DataTypeName = type;
                tag.LogicalAddress = address;
            }
            else action = "unchanged";
            bool accessible = (bool)entry["accessible"], writable = (bool)entry["writable"],
                visible = (bool)entry["visible"];
            if (tag.ExternalAccessible != accessible || tag.ExternalWritable != writable
                || tag.ExternalVisible != visible)
            {
                if (action == "unchanged" && !(bool)entry["replace"])
                    throw new Refusal("CONFLICT", "the tag " + name + " is different");
                // The other two only hold for an accessible tag.
                if (accessible) tag.ExternalAccessible = true;
                if (tag.ExternalWritable != writable) tag.ExternalWritable = writable;
                if (tag.ExternalVisible != visible) tag.ExternalVisible = visible;
                if (!accessible) tag.ExternalAccessible = false;
                if (action == "unchanged") action = "replaced";
            }
            var comment = (string)entry["comment"];
            var item = comment == "" ? null
                : tag.Comment.Items.FirstOrDefault(i => i.Language.Culture.Name == Text("culture"));
            if (item != null && item.Text != comment) item.Text = comment;
        }
        catch (EngineeringException e)
        {
            throw new Refusal("SDK_IMPORT_FAILED", "tag " + name + " " + address + ": " + e.Message.Trim());
        }
        return Map("name", name, "action", action);
    }

    static void Backup(PlcBlock old, string path)
    {
        try { old.Export(new FileInfo(path), ExportOptions.WithDefaults); }
        catch (EngineeringException e)
        {
            throw new Refusal("BACKUP_FAILED",
                "the old " + old.Name + " cannot be saved before it is replaced: " + e.Message.Trim());
        }
    }

    static void Collect(CompilerResultMessageComposition list, string path, List<object> into)
    {
        foreach (var m in list)
        {
            var here = string.IsNullOrEmpty(m.Path) ? path : (path == "" ? m.Path : path + " / " + m.Path);
            // The last line only repeats the numbers.
            if (into.Count < 200 && here != "" && !string.IsNullOrEmpty(m.Description)
                && (m.State == CompilerResultState.Error || m.State == CompilerResultState.Warning))
            {
                var level = m.State == CompilerResultState.Error ? "error" : "warning";
                if (!into.Cast<Dictionary<string, object>>().Any(x => (string)x["path"] == here && (string)x["text"] == m.Description))
                    into.Add(Map("level", level, "path", here, "text", m.Description));
            }
            Collect(m.Messages, here, into);
        }
    }

