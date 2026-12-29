#if HMI
    /// Screens, tags, connections and text lists of the panels.
    List<object> Panels(List<Device> devices)
    {
        var found = new List<object>();
        foreach (var device in devices)
        {
            var items = new Stack<DeviceItem>(device.DeviceItems);
            while (items.Count > 0)
            {
                var item = items.Pop();
                foreach (var child in item.DeviceItems) items.Push(child);
                var container = item.GetService<SoftwareContainer>();
                var panel = container == null ? null : container.Software as HmiTarget;
                if (panel == null) continue;
                var entries = new List<object>();
                var owner = panel.Name;
                Screens(entries, owner, panel.ScreenFolder.Screens, panel.ScreenFolder.Folders, "");
                Templates(entries, owner, panel.ScreenTemplateFolder.ScreenTemplates, panel.ScreenTemplateFolder.Folders, "");
                foreach (var p in panel.ScreenPopupFolder.ScreenPopups)
                    Add(entries, owner, "popup", p.Name, "", "", null, Map(), f => p.Export(f, ExportOptions.None));
                Tables(entries, owner, panel.TagFolder.TagTables, panel.TagFolder.Folders, "");
                foreach (var c in panel.Connections)
                    Add(entries, owner, "connection", c.Name, "", "", null, Map(), f => c.Export(f, ExportOptions.None));
                foreach (var t in panel.TextLists)
                    Add(entries, owner, "textlist", t.Name, "", "", null, Map(), f => t.Export(f, ExportOptions.None));
                found.Add(Map("name", panel.Name, "device", device.Name, "entries", entries));
            }
        }
        return found;
    }

    void Screens(List<object> entries, string owner, ScreenComposition list, ScreenUserFolderComposition folders, string path)
    {
        foreach (var s in list)
            Add(entries, owner, "screen", s.Name, path, "", null, Map(), f => s.Export(f, ExportOptions.None));
        foreach (var g in folders) Screens(entries, owner, g.Screens, g.Folders, Below(path, g.Name));
    }

    void Templates(List<object> entries, string owner, ScreenTemplateComposition list, ScreenTemplateUserFolderComposition folders, string path)
    {
        foreach (var s in list)
            Add(entries, owner, "template", s.Name, path, "", null, Map(), f => s.Export(f, ExportOptions.None));
        foreach (var g in folders) Templates(entries, owner, g.ScreenTemplates, g.Folders, Below(path, g.Name));
    }

    void Tables(List<object> entries, string owner, TagTableComposition list, TagUserFolderComposition folders, string path)
    {
        foreach (var t in list)
            Add(entries, owner, "hmitags", t.Name, path, "", null, Map(), f => t.Export(f, ExportOptions.None));
        foreach (var g in folders) Tables(entries, owner, g.TagTables, g.Folders, Below(path, g.Name));
    }
#else
    List<object> Panels(List<Device> devices) { return new List<object>(); }
#endif

    static void DeviceFolder(DeviceUserGroup group, string path, Action<Device, string> add)
    {
        var own = Below(path, group.Name);
        foreach (var d in group.Devices) add(d, own);
        foreach (var g in group.Groups) DeviceFolder(g, own, add);
    }

    /// The names of the device and its port, for example of the partner of a cable.
    static string[] PortName(NetworkPort port)
    {
        var item = port.OwnedBy as IEngineeringObject;
        var name = item == null ? "" : Attribute(item, "Name");
        while (item != null && !(item is Device)) item = item.Parent;
        return new[] { item == null ? "" : ((Device)item).Name, name };
    }

    object Hardware(DeviceItem item)
    {
        var map = Map("name", item.Name, "type", item.TypeIdentifier ?? "", "position", item.PositionNumber,
            "class", item.Classification.ToString(), "builtIn", item.IsBuiltIn);
        var more = Attribute(item, "TypeName");
        if (more != "") map["typeName"] = more;
        var addresses = item.Addresses.Select(a => (object)Map("io", a.IoType.ToString(),
            "start", a.StartAddress, "bits", a.Length)).ToList();
        var telegrams = new Dictionary<string, object>();
        Telegrams(item, addresses, telegrams);
        if (addresses.Count > 0) map["addresses"] = addresses;
        var container = item.GetService<SoftwareContainer>();
        if (container != null && container.Software != null) map["software"] = container.Software.GetType().Name;
        var net = item.GetService<NetworkInterface>();
        if (net != null)
            map["net"] = Map("type", net.InterfaceType.ToString(), "mode", net.InterfaceOperatingMode.ToString(),
                "nodes", net.Nodes.Select(n => (object)Map("name", n.Name,
                    "subnet", n.ConnectedSubnet == null ? "" : n.ConnectedSubnet.Name,
                    "address", Attribute(n, "Address"), "mask", Attribute(n, "SubnetMask"),
                    "router", Attribute(n, "UseRouter") == "True" ? Attribute(n, "RouterAddress") : "",
                    "pnName", Attribute(n, "PnDeviceName"))).ToList(),
                "controls", net.IoControllers.Where(c => c.IoSystem != null).Select(c => c.IoSystem.Name).ToList(),
                "belongsTo", net.IoConnectors.Where(c => c.ConnectedToIoSystem != null)
                    .Select(c => c.ConnectedToIoSystem.Name).ToList());
        var port = item.GetService<NetworkPort>();
        if (port != null) map["cables"] = port.ConnectedPorts.Select(p => PortName(p)).ToList();
        var parameters = Parameters(item);
        foreach (var telegram in telegrams) parameters[telegram.Key] = telegram.Value;
        if (parameters.Count > 0) map["params"] = parameters;
        var channels = item.Channels.Select(c => (object)Map("io", c.IoType.ToString(), "number", c.Number,
            "type", c.Type.ToString(), "params", Parameters(c))).ToList();
        if (channels.Count > 0) map["channels"] = channels;
        var drive = Flag("drives") ? Drive(item) : new List<object>();
        if (drive.Count > 0) map["drive"] = drive;
        var items = item.DeviceItems.Select(i => Hardware(i)).ToList();
        if (items.Count > 0) map["items"] = items;
        return map;
    }

    /// Told elsewhere, or of no use to a reader.
    static readonly HashSet<string> Told = new HashSet<string> {
        "Name", "TypeName", "TypeIdentifier", "PositionNumber", "Classification", "IsBuiltIn", "IsPlugged",
        "OrderNumber", "Container", "Address", "Parent" };

    static Dictionary<string, object> Parameters(IEngineeringObject item)
    {
        var map = new Dictionary<string, object>();
        IList<string> names;
        try { names = item.GetAttributeInfos().Select(i => i.Name).Where(n => !Told.Contains(n)).ToList(); }
        catch (EngineeringException) { return map; }
        if (names.Count == 0) return map;
        IList<object> values = null;
        // All at once is much faster, but one that cannot be read spoils it.
        try { values = item.GetAttributes(names); }
        catch (EngineeringException) { }
        for (var i = 0; i < names.Count; i++)
        {
            object value = null;
            try { value = values != null ? values[i] : item.GetAttribute(names[i]); }
            catch (EngineeringException) { }
            var text = Plain(value);
            if (text != "") map[names[i]] = text;
        }
        return map;
    }

    static string Plain(object value)
    {
        if (value == null) return "";
        var type = value.GetType();
        if (!(type.IsPrimitive || type.IsEnum || value is string || value is DateTime)) return "";
        var text = Convert.ToString(value, System.Globalization.CultureInfo.InvariantCulture).Trim();
        return text.Length > 200 ? text.Substring(0, 200) : text;
    }

    /// Motor, limits, ramps and telegram of a SINAMICS drive.
    static readonly int[] Wanted = {
        15, 100, 205, 304, 305, 307, 308, 310, 311, 335, 640, 922, 1000, 1080, 1082, 1120, 1121, 1300, 1520, 1521, 2000 };

    /// The inputs and outputs of a drive belong to its telegrams, and not to its modules.
    static void Telegrams(DeviceItem item, List<object> addresses, Dictionary<string, object> facts)
    {
        try
        {
            var container = item.GetService<Siemens.Engineering.MC.Drives.DriveObjectContainer>();
            if (container == null) return;
            foreach (var drive in container.DriveObjects)
                foreach (var telegram in drive.Telegrams)
                {
                    facts["Telegram " + telegram.Type] = telegram.TelegramNumber.ToString();
                    addresses.AddRange(telegram.Addresses.Select(a => (object)Map("io", a.IoType.ToString(),
                        "start", a.StartAddress, "bits", a.Length)));
                }
        }
        catch (EngineeringException) { }
    }

    static List<object> Drive(DeviceItem item)
    {
        var found = new List<object>();
        try
        {
            var container = item.GetService<Siemens.Engineering.MC.Drives.DriveObjectContainer>();
            if (container == null) return found;
            foreach (var drive in container.DriveObjects)
                foreach (var number in Wanted)
                {
                    var p = drive.Parameters.Find(number, 0) ?? drive.Parameters.Find(number, -1);
                    if (p != null) found.Add(Map("name", p.Name, "text", p.ParameterText ?? "", "value", Plain(p.Value), "unit", p.Unit ?? ""));
                }
        }
        catch (EngineeringException) { }
        return found;
    }

    object Program(Cpu cpu)
    {
        var plc = cpu.Software;
        var entries = new List<object>();
        Action<PlcTagTableGroup, string> tables = null;
        tables = (group, path) =>
        {
            foreach (var t in group.TagTables)
                Add(entries, cpu.Name, "tags", t.Name, path, Stamp(t.ModifiedTimeStamp), null,
                    Map("default", t.IsDefault), f => t.Export(f, ExportOptions.None));
            foreach (var g in group.Groups) tables(g, Below(path, g.Name));
        };
        tables(plc.TagTableGroup, "");
        Action<PlcTypeGroup, string> types = null;
        types = (group, path) =>
        {
            foreach (var t in group.Types)
                Add(entries, cpu.Name, "type", t.Name, path, Stamp(t.ModifiedDate, t.InterfaceModifiedDate), t,
                    Map(), f => t.Export(f, ExportOptions.None));
            foreach (var g in group.Groups) types(g, Below(path, g.Name));
        };
        types(plc.TypeGroup, "");
        Func<PlcBlock, Dictionary<string, object>> about = b => Map("class", b.GetType().Name, "number", b.Number,
            "language", b.ProgrammingLanguage.ToString(), "protected", b.IsKnowHowProtected);
        Action<PlcBlockGroup, string> blocks = null;
        blocks = (group, path) =>
        {
            foreach (var b in group.Blocks)
                Add(entries, cpu.Name, "block", b.Name, path,
                    Stamp(b.ModifiedDate, b.CodeModifiedDate, b.InterfaceModifiedDate, b.ParameterModified, b.StructureModified),
                    b, about(b), f => b.Export(f, ExportOptions.None));
            foreach (var g in group.Groups) blocks(g, Below(path, g.Name));
        };
        blocks(plc.BlockGroup, "");
        // What TIA Portal has made by itself is listed only.
        Action<PlcSystemBlockGroup, string> system = null;
        system = (group, path) =>
        {
            foreach (var b in group.Blocks) Add(entries, cpu.Name, "system", b.Name, path, "", null, about(b), null);
            foreach (var g in group.Groups) system(g, Below(path, g.Name));
        };
        foreach (var g in plc.BlockGroup.SystemBlockGroups) system(g, g.Name);
        Action<PlcWatchAndForceTableGroup, string> watch = null;
        watch = (group, path) =>
        {
            foreach (var t in group.WatchTables)
                Add(entries, cpu.Name, "watch", t.Name, path, "", null, Map(), f => t.Export(f, ExportOptions.None));
            foreach (var g in group.Groups) watch(g, Below(path, g.Name));
        };
        watch(plc.WatchAndForceTableGroup, "");
        return Map("name", cpu.Name, "type", cpu.TypeName, "order", cpu.OrderNumber.Trim(), "entries", entries);
    }

    static void CompileOne(IEngineeringServiceProvider item, string name, List<object> messages)
    {
        var compiler = item.GetService<ICompilable>();
        if (compiler == null) return;
        Stage("compile " + name);
        try { Collect(compiler.Compile().Messages, "", messages); }
        catch (EngineeringException e)
        {
            var text = e.Message.Trim();
            if (!messages.Cast<Dictionary<string, object>>().Any(m => (string)m["path"] == name && (string)m["text"] == text))
                messages.Add(Map("level", "warning", "path", name, "text", text));
        }
    }

    static string Below(string path, string name)
    {
        // A folder can have a slash in its name, as in "AK/AE".
        name = name.Replace("/", "\u2215");
        return path == "" ? name : path + "/" + name;
    }

