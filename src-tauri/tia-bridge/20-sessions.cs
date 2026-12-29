    // -- sessions -----------------------------------------------------------

    static object List()
    {
        return TiaPortal.GetProcesses().Select(p => (object)Map(
            "processId", p.Id,
            "project", p.ProjectPath == null ? "" : p.ProjectPath.FullName,
            "withWindow", p.Mode == TiaPortalMode.WithUserInterface)).ToList();
    }

    // -- the window -----------------------------------------------------------

    /// Puts the window of TIA Portal into a rectangle of the screen. It is found by its
    /// process, or by the file of its project, which may still be loading.
    object Arrange()
    {
        try { Native.SetProcessDpiAwarenessContext(new IntPtr(-4)); }
        catch (EntryPointNotFoundException) { }
        var file = Text("project");
        int wanted;
        int.TryParse(Text("processId"), out wanted);
        var end = DateTime.UtcNow.AddSeconds(180);
        Stage("open");
        while (DateTime.UtcNow < end)
        {
            var portal = TiaPortal.GetProcesses().FirstOrDefault(p => file == ""
                ? p.Id == wanted
                : p.ProjectPath != null && Same(p.ProjectPath.FullName, file));
            if (portal != null)
            {
                if (portal.Mode != TiaPortalMode.WithUserInterface)
                    throw new Refusal("NO_WINDOW", "this TIA Portal runs without a window");
                using (var process = System.Diagnostics.Process.GetProcessById(portal.Id))
                {
                    var window = process.MainWindowHandle;
                    if (window != IntPtr.Zero && Native.IsWindowVisible(window))
                    {
                        Place(window);
                        return Map("processId", portal.Id);
                    }
                }
            }
            System.Threading.Thread.Sleep(1000);
        }
        throw new Refusal("NO_WINDOW", "TIA Portal has not opened the project in time");
    }

    int Number(string key) { return Convert.ToInt32(request[key]); }

    void Place(IntPtr window)
    {
        Native.ShowWindow(window, 9);
        int x = Number("x"), y = Number("y"), width = Number("width"), height = Number("height");
        Native.SetWindowPos(window, IntPtr.Zero, x, y, width, height, 0x0040);
        // Windows counts an invisible frame in, which would leave a gap between the two.
        Native.Rect all, seen;
        if (Native.GetWindowRect(window, out all)
            && Native.DwmGetWindowAttribute(window, 9, out seen, 16) == 0)
            Native.SetWindowPos(window, IntPtr.Zero, x - (seen.Left - all.Left), y - (seen.Top - all.Top),
                width + (seen.Left - all.Left) + (all.Right - seen.Right),
                height + (seen.Top - all.Top) + (all.Bottom - seen.Bottom), 0x0040);
        Native.SetForegroundWindow(window);
    }

    object WithTia(Func<TiaPortal, object> work)
    {
        int id;
        if (!int.TryParse(Text("processId"), out id)) throw new Refusal("BAD_REQUEST", "no processId");
        var process = TiaPortal.GetProcesses().FirstOrDefault(p => p.Id == id);
        if (process == null) throw new Refusal("PROJECT_CLOSED", "this TIA Portal is not running any more");
        Stage("attach");
        // Dispose of an attached portal only detaches; the window of the user stays.
        using (var tia = process.Attach()) return work(tia);
    }

    static ProjectBase Project(TiaPortal tia)
    {
        ProjectBase project = tia.Projects.FirstOrDefault();
        if (project == null) project = tia.LocalSessions.Select(s => (ProjectBase)s.Project).FirstOrDefault();
        if (project == null) throw new Refusal("PROJECT_CLOSED", "no project is open in this TIA Portal");
        return project;
    }

    class Cpu
    {
        public string Name, TypeName, OrderNumber;
        public PlcSoftware Software;
        public DeviceItem Item;
    }

    static IEnumerable<Device> Devices(ProjectBase project)
    {
        foreach (var d in project.Devices) yield return d;
        foreach (var d in project.UngroupedDevicesGroup.Devices) yield return d;
        var groups = new Stack<DeviceUserGroup>(project.DeviceGroups);
        while (groups.Count > 0)
        {
            var group = groups.Pop();
            foreach (var d in group.Devices) yield return d;
            foreach (var g in group.Groups) groups.Push(g);
        }
    }

    static List<Cpu> Cpus(ProjectBase project)
    {
        var found = new List<Cpu>();
        foreach (var device in Devices(project))
        {
            var items = new Stack<DeviceItem>(device.DeviceItems);
            while (items.Count > 0)
            {
                var item = items.Pop();
                foreach (var child in item.DeviceItems) items.Push(child);
                var container = item.GetService<SoftwareContainer>();
                var software = container == null ? null : container.Software as PlcSoftware;
                if (software == null || found.Any(c => c.Name == software.Name)) continue;
                found.Add(new Cpu
                {
                    Name = software.Name,
                    Software = software,
                    Item = item,
                    TypeName = Attribute(item, "TypeName"),
                    OrderNumber = Attribute(item, "OrderNumber") + " " + Attribute(item, "FirmwareVersion"),
                });
            }
        }
        return found;
    }

    static string Attribute(IEngineeringObject item, string name)
    {
        try { return Convert.ToString(item.GetAttribute(name)); }
        catch (EngineeringException) { return ""; }
    }

    Cpu Chosen(ProjectBase project)
    {
        var name = Text("cpu");
        var cpu = Cpus(project).FirstOrDefault(c => c.Name == name);
        if (cpu == null) throw new Refusal("TARGET_AMBIGUOUS", "there is no CPU " + name + " in the project");
        return cpu;
    }

