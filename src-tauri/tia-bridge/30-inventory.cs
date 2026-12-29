    // -- what is there ------------------------------------------------------

    static IEnumerable<PlcBlock> Blocks(PlcBlockGroup group)
    {
        foreach (var b in group.Blocks) yield return b;
        foreach (var g in group.Groups) foreach (var b in Blocks(g)) yield return b;
    }

    /// The folders that the user has made, with their paths.
    static IEnumerable<KeyValuePair<string, PlcBlockGroup>> Groups(PlcBlockGroup group, string path)
    {
        foreach (var g in group.Groups)
        {
            var own = path == "" ? g.Name : path + "/" + g.Name;
            yield return new KeyValuePair<string, PlcBlockGroup>(own, g);
            foreach (var inner in Groups(g, own)) yield return inner;
        }
    }

    /// The folder with this path; what is missing of it is made.
    static PlcBlockGroup Folder(PlcBlockGroup root, string path)
    {
        var at = root;
        foreach (var name in path.Split(new[] { '/' }, StringSplitOptions.RemoveEmptyEntries))
            at = at.Groups.FirstOrDefault(g => Same(g.Name, name)) ?? at.Groups.Create(name);
        return at;
    }

    static IEnumerable<PlcTagTable> Tables(PlcTagTableGroup group)
    {
        foreach (var t in group.TagTables) yield return t;
        foreach (var g in group.Groups) foreach (var t in Tables(g)) yield return t;
    }

    static IEnumerable<PlcType> Types(PlcTypeGroup group)
    {
        foreach (var t in group.Types) yield return t;
        foreach (var g in group.Groups) foreach (var t in Types(g)) yield return t;
    }

    static object Inventory(PlcSoftware plc)
    {
        return Map(
            "blocks", Blocks(plc.BlockGroup).Select(b => (object)Map(
                "name", b.Name, "kind", b.GetType().Name, "number", b.Number,
                "language", b.ProgrammingLanguage.ToString(), "protected", b.IsKnowHowProtected)).ToList(),
            "tables", Tables(plc.TagTableGroup).Select(t => (object)Map(
                "name", t.Name, "tags", t.Tags.Select(x => (object)Map(
                    "name", x.Name, "address", x.LogicalAddress, "type", x.DataTypeName,
                    "accessible", x.ExternalAccessible, "writable", x.ExternalWritable,
                    "visible", x.ExternalVisible)).ToList())).ToList(),
            "types", Types(plc.TypeGroup).Select(t => t.Name).ToList());
    }

    object Inspect(TiaPortal tia)
    {
        Stage("inspect");
        var project = Project(tia);
        var wanted = Text("cpu");
        return Map(
            "project", project.Name,
            "path", project.Path == null ? "" : project.Path.FullName,
            "modified", project.IsModified,
            "culture", project.LanguageSettings.EditingLanguage.Culture.Name,
            "cpus", Cpus(project).Select(c =>
            {
                var cpu = Map("name", c.Name, "type", c.TypeName, "order", c.OrderNumber.Trim(),
                    "online", OnlineStateOf(c.Item));
                if (c.Name == wanted) cpu["inventory"] = Inventory(c.Software);
                return (object)cpu;
            }).ToList());
    }

    static string OnlineStateOf(DeviceItem item)
    {
        var provider = item.GetService<OnlineProvider>();
        return provider == null ? "unknown" : provider.State.ToString().ToLowerInvariant();
    }

    // -- TIA to files -------------------------------------------------------

    object Export(TiaPortal tia)
    {
        var folder = Text("folder");
        var plc = Chosen(Project(tia)).Software;
        if (Flag("compile"))
        {
            Stage("compile");
            plc.GetService<ICompilable>().Compile();
        }
        var files = new List<object>();
        var number = 0;
        Action<string, string, Action<FileInfo>> save = (kind, name, export) =>
        {
            var file = (++number).ToString("D4") + ".xml";
            Stage("export " + name);
            try
            {
                export(new FileInfo(Path.Combine(folder, file)));
                files.Add(Map("kind", kind, "name", name, "file", file));
            }
            catch (EngineeringException e)
            {
                files.Add(Map("kind", kind, "name", name, "error", e.Message.Trim()));
            }
        };
        foreach (var t in Tables(plc.TagTableGroup).ToList())
        {
            save("tags", t.Name, f => t.Export(f, ExportOptions.WithDefaults));
            ((Dictionary<string, object>)files.Last())["default"] = t.IsDefault;
        }
        foreach (var t in Types(plc.TypeGroup).ToList())
            save("type", t.Name, f => t.Export(f, ExportOptions.WithDefaults));
        var groups = Groups(plc.BlockGroup, "").ToList();
        foreach (var b in Blocks(plc.BlockGroup).ToList())
        {
            save("block", b.Name, f => b.Export(f, ExportOptions.WithDefaults));
            var place = groups.FirstOrDefault(g => g.Value.Equals(b.Parent));
            ((Dictionary<string, object>)files.Last())["group"] = place.Key ?? "";
        }
        return Map("files", files, "groups", groups.Select(g => g.Key).ToList(),
            "uncompiled", Blocks(plc.BlockGroup).Any(b => !b.IsConsistent) || Types(plc.TypeGroup).Any(t => !t.IsConsistent));
    }

