    // -- a whole project ------------------------------------------------------

    /// Opens the project without a window. It is closed without saving, so what the
    /// compiler changes never reaches the disk.
    object WithProject(Func<ProjectBase, object> work)
    {
        if (Text("path") == "") return WithTia(tia => work(Project(tia)));
        var file = new FileInfo(Text("path"));
        if (!file.Exists) throw new Refusal("PROJECT_CLOSED", "there is no file " + file.FullName);
        Stage("start");
        using (var tia = new TiaPortal(TiaPortalMode.WithoutUserInterface))
        {
            Started(tia);
            Stage("open");
            var project = tia.Projects.Open(file);
            try { return work(project); }
            finally { project.Close(); }
        }
    }

    /// The application ends this TIA Portal when it has to end the worker: nobody else would.
    static void Started(TiaPortal tia)
    {
        Console.WriteLine("#pid " + tia.GetCurrentProcess().Id);
        Console.Out.Flush();
    }

    /// One file to hand out. They are listed first, so that the user sees how many there are.
    class Task
    {
        public string Name;
        public IEngineeringServiceProvider Item;
        public Dictionary<string, object> Entry;
        public Action<FileInfo> Export;
        public bool OfPanel;
    }

    readonly List<Task> tasks = new List<Task>();
    /// Stamps of the last import: what still has the same one is not read again.
    readonly Dictionary<string, string> known = new Dictionary<string, string>();
    int files;

    /// The application asks to stop with a file, because its own process cannot reach in.
    void Check()
    {
        if (File.Exists(Path.Combine(Text("folder"), "cancel"))) throw new Refusal("CANCELLED", "stopped by the user");
    }

    /// Devices, networks and the program of every CPU. Nothing in the project is changed,
    /// apart from blocks that are compiled when that was asked for.
    object Everything(ProjectBase project)
    {
        foreach (var entry in Entries("known")) known[(string)entry["key"]] = (string)entry["stamp"];
        Stage("subnets");
        var subnets = project.Subnets.Select(s => (object)Map("name", s.Name, "type", s.NetType.ToString(),
            "ioSystems", s.IoSystems.Select(i => (object)Map("name", i.Name, "number", i.Number)).ToList())).ToList();
        var devices = new List<object>();
        var all = Devices(project).ToList();
        if (Flag("hardware"))
        {
            var seen = 0;
            Action<Device, string> add = (device, group) =>
            {
                Check();
                Stage("progress " + (++seen) + "/" + all.Count + " device " + device.Name);
                devices.Add(Map("name", device.Name, "type", device.TypeIdentifier ?? "", "group", group,
                    "comment", Attribute(device, "Comment"),
                    "items", device.DeviceItems.Select(i => Hardware(i)).ToList()));
            };
            foreach (var d in project.Devices) add(d, "");
            foreach (var g in project.DeviceGroups) DeviceFolder(g, "", add);
            foreach (var d in project.UngroupedDevicesGroup.Devices) add(d, "\u0001");
        }
        Stage("list");
        var cpus = Cpus(project).Select(c => Program(c)).ToList();
        var panels = Flag("hmi") ? Panels(all) : new List<object>();
        var messages = Run(tasks);
        foreach (var cpu in cpus) ((Dictionary<string, object>)cpu)["messages"] = messages;
        return Map("project", project.Name,
            "path", project.Path == null ? "" : project.Path.FullName,
            "culture", project.LanguageSettings.EditingLanguage.Culture.Name,
            "languages", project.LanguageSettings.ActiveLanguages.Select(l => l.Culture.Name).ToList(),
            "author", project.Author ?? "", "comment", Attribute(project, "Comment"),
            "hardware", Flag("hardware"), "subnets", subnets, "devices", devices, "cpus", cpus, "panels", panels);
    }

    /// Writes the files, and tries what was refused again once it is compiled.
    List<object> Run(List<Task> list)
    {
        var messages = new List<object>();
        var refused = new List<Task>();
        var done = 0;
        foreach (var task in list)
        {
            Check();
            // Panels are slower than blocks, and the time that is left is told for each.
            Stage("progress " + (++done) + "/" + list.Count + (task.OfPanel ? " panel " : " export ") + task.Name);
            if (!Hand(task)) refused.Add(task);
        }
        // One after the other and handed out at once: a compiled block makes those that use
        // it inconsistent. A second round helps the ones whose data types came later.
        for (var round = 0; round < 2 && Flag("compile"); round++)
            foreach (var task in refused.Where(x => x.Item != null).ToList())
            {
                Check();
                CompileOne(task.Item, task.Name, messages);
                if (Hand(task)) refused.Remove(task);
            }
        return messages;
    }

    bool Hand(Task task)
    {
        var file = (++files).ToString("D5") + ".xml";
        try
        {
            task.Export(new FileInfo(Path.Combine(Text("folder"), file)));
            task.Entry["file"] = file;
            task.Entry.Remove("error");
            return true;
        }
        catch (EngineeringException e)
        {
            task.Entry["error"] = e.Message.Trim();
            return false;
        }
    }

    void Add(List<object> entries, string owner, string kind, string name, string group, string stamp,
        IEngineeringServiceProvider item, Dictionary<string, object> more, Action<FileInfo> export)
    {
        more["kind"] = kind;
        more["name"] = name;
        more["group"] = group;
        more["stamp"] = stamp;
        entries.Add(more);
        if (export == null) return;
        string old;
        if (stamp != "" && known.TryGetValue(owner + "|" + kind + "|" + name, out old) && old == stamp)
        {
            more["same"] = true;
            return;
        }
        tasks.Add(new Task { Name = name, Item = item, Entry = more, Export = export,
            OfPanel = kind != "block" && kind != "type" && kind != "tags" && kind != "watch" });
    }

    static string Stamp(params DateTime[] dates)
    {
        return string.Join("-", dates.Select(d => d.Ticks.ToString("x")).ToArray());
    }

