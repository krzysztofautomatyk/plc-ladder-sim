// The only program that talks to TIA Portal: a worker of one command.
//
//   TiaBridge.exe <folder of Siemens.Engineering.dll>   request (JSON) on stdin
//
// The answer is the last line of stdout. The worker opens no port and never downloads
// to a PLC. It goes online only to compare, when the user has asked for exactly that. It is compiled on the computer of the user against
// the Openness that is installed there, so no file of Siemens is distributed. The
// compiler of .NET Framework knows C# 5 only.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;
using System.Web.Script.Serialization;
using Siemens.Engineering;
using Siemens.Engineering.Compiler;
using Siemens.Engineering.HW;
using Siemens.Engineering.HW.Features;
using Siemens.Engineering.Online;
using Siemens.Engineering.SW;
using Siemens.Engineering.SW.Blocks;
using Siemens.Engineering.SW.Tags;
using Siemens.Engineering.SW.Types;
using Siemens.Engineering.SW.WatchAndForceTables;
#if HMI
using Siemens.Engineering.Hmi;
using Siemens.Engineering.Hmi.Screen;
using Siemens.Engineering.Hmi.Tag;
#endif

/// <summary>A refusal with a code that the application explains.</summary>
public class Refusal : Exception
{
    public readonly string Code;
    public Refusal(string code, string message) : base(message) { Code = code; }
}

public static class Program
{
    static string sdk;

    [STAThread]
    public static int Main(string[] args)
    {
        Console.OutputEncoding = new UTF8Encoding(false);
        var json = new JavaScriptSerializer { MaxJsonLength = 64 * 1024 * 1024 };
        var answer = new Dictionary<string, object>();
        try
        {
            sdk = args[0];
            AppDomain.CurrentDomain.AssemblyResolve += Resolve;
            var input = new StreamReader(Console.OpenStandardInput(), new UTF8Encoding(false)).ReadToEnd();
            var request = json.Deserialize<Dictionary<string, object>>(input);
            answer["data"] = Run(request);
            answer["ok"] = true;
        }
        catch (Exception e)
        {
            if (e is TargetInvocationException && e.InnerException != null) e = e.InnerException;
            var refusal = e as Refusal;
            answer["ok"] = false;
            answer["code"] = refusal != null ? refusal.Code : Classify(e);
            answer["error"] = e.Message.Trim();
        }
        Console.WriteLine();
        Console.WriteLine(json.Serialize(answer));
        Console.Out.Flush();
        return 0;
    }

    static string Classify(Exception e)
    {
        var name = e.GetType().Name;
        if (name.Contains("Security")) return "AUTH_DENIED";
        if (e is FileNotFoundException || e is BadImageFormatException) return "SDK_MISMATCH";
        return "SDK_ERROR";
    }

    static Assembly Resolve(object sender, ResolveEventArgs e)
    {
        var name = new AssemblyName(e.Name).Name;
        if (!name.StartsWith("Siemens.Engineering", StringComparison.Ordinal)) return null;
        var path = Path.Combine(sdk, name + ".dll");
        return File.Exists(path) ? Assembly.LoadFrom(path) : null;
    }

    // Apart from Main, so that the types of Siemens load after the resolver is there.
    [MethodImpl(MethodImplOptions.NoInlining)]
    static object Run(Dictionary<string, object> request) { return new Worker(request).Run(); }
}

static class Native
{
    public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    public delegate bool Seen(IntPtr window, IntPtr unused);
    [DllImport("user32.dll")] public static extern bool EnumWindows(Seen seen, IntPtr unused);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")]
    public static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("dwmapi.dll")]
    public static extern int DwmGetWindowAttribute(IntPtr window, int what, out Rect rect, int size);
}

public class Worker
{
    readonly Dictionary<string, object> request;
    public Worker(Dictionary<string, object> request) { this.request = request; }

    string Text(string key)
    {
        object value;
        return request.TryGetValue(key, out value) && value != null ? value.ToString() : "";
    }

    bool Flag(string key) { return Text(key) == "True"; }

    static void Stage(string text)
    {
        last = text;
        Console.WriteLine("#" + text.Replace('\r', ' ').Replace('\n', ' '));
        Console.Out.Flush();
    }

    static Dictionary<string, object> Map(params object[] pairs)
    {
        var map = new Dictionary<string, object>();
        for (var i = 0; i + 1 < pairs.Length; i += 2) map[(string)pairs[i]] = pairs[i + 1];
        return map;
    }

    /// TIA Portal asks the user whether this program may come in, in a window that often
    /// lies under others. It is brought to the front; the answer is up to the user.
    static void WatchForQuestion()
    {
        var watcher = new System.Threading.Thread(() =>
        {
            var shown = IntPtr.Zero;
            while (true)
            {
                var found = IntPtr.Zero;
                Native.EnumWindows((window, unused) =>
                {
                    if (!Native.IsWindowVisible(window)) return true;
                    var title = new StringBuilder(64);
                    Native.GetWindowText(window, title, title.Capacity);
                    if (!title.ToString().StartsWith("Openness access", StringComparison.Ordinal)) return true;
                    found = window;
                    return false;
                }, IntPtr.Zero);
                if (found != IntPtr.Zero && found != shown)
                {
                    Stage("consent");
                    Native.SetWindowPos(found, new IntPtr(-1), 0, 0, 0, 0, 0x0043);
                    Native.SetForegroundWindow(found);
                }
                shown = found;
                System.Threading.Thread.Sleep(500);
            }
        });
        watcher.IsBackground = true;
        watcher.Start();
    }

    public object Run()
    {
        if (Text("command") != "list") WatchForQuestion();
        switch (Text("command"))
        {
            case "list": return List();
            case "arrange": return Arrange();
            case "inspect": return WithTia(tia => Inspect(tia));
            case "export": return WithTia(tia => Export(tia));
            case "import": return WithTia(tia => Import(tia));
            case "create": return Create();
            case "everything": return WithProject(p => Everything(p));
            case "tools": return WithProject(p => Tools(p));
            case "take": return WithTia(tia => Take(tia));
            case "interfaces": return WithProject(p => Interfaces(p));
            case "compare": return WithProject(p => Compare(p));
            default: throw new Refusal("BAD_REQUEST", "unknown command");
        }
    }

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
            Stage("open");
            var project = tia.Projects.Open(file);
            try { return work(project); }
            finally { project.Close(); }
        }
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

    // -- the PLC itself -----------------------------------------------------------

    /// The ways that this computer has to the PLC. Nothing is connected.
    object Interfaces(ProjectBase project)
    {
        var found = new List<object>();
        foreach (var cpu in Cpus(project))
        {
            var online = cpu.Item.GetService<OnlineProvider>();
            if (online == null) continue;
            foreach (var mode in online.Configuration.Modes)
                foreach (var pc in mode.PcInterfaces)
                    foreach (var target in pc.TargetInterfaces)
                        found.Add(Map("cpu", cpu.Name, "mode", mode.Name, "pc", pc.Name, "number", pc.Number, "target", target.Name,
                            "addresses", target.Addresses.Select(a => a.Address).ToList()));
        }
        return found;
    }

    /// Reads the program of the PLC and compares it. Nothing is written there.
    object Compare(ProjectBase project)
    {
        var cpu = Chosen(project);
        var online = cpu.Item.GetService<OnlineProvider>();
        if (online == null) throw new Refusal("SDK_ERROR", "this CPU has no online access");
        var ours = online.State != OnlineState.Online;
        if (ours)
        {
            var mode = online.Configuration.Modes.Find(Text("mode"));
            var pc = mode == null ? null : mode.PcInterfaces.Find(Text("pc"), Number("number"));
            var target = pc == null ? null : pc.TargetInterfaces.Find(Text("target"));
            if (target == null) throw new Refusal("NO_INTERFACE", "this interface is not there any more");
            online.Configuration.ApplyConfiguration(target);
            var question = "";
            // Neither a password nor a certificate is accepted here: that is up to the user.
            online.Configuration.OnlineLegitimation += asked => { question = asked.GetType().Name; };
            Stage("online");
            var state = OnlineState.NotReachable;
            try { state = online.GoOnline(); }
            catch (EngineeringException e)
            {
                throw new Refusal(question == "" ? "NOT_REACHABLE" : "NEEDS_LOGIN", e.Message.Trim());
            }
            if (state != OnlineState.Online)
                throw new Refusal(question == "" && state != OnlineState.Protected ? "NOT_REACHABLE" : "NEEDS_LOGIN", state.ToString());
        }
        try
        {
            Stage("compare");
            using (Alive()) return Differences(cpu);
        }
        finally { if (ours) online.GoOffline(); }
    }

    static object Differences(Cpu cpu)
    {
        var rows = new List<object>();
        var equal = 0;
        Action<Siemens.Engineering.Compare.CompareResultElement, string> look = null;
        look = (element, path) =>
        {
            // The side without it is named "Does not exist".
            var name = element.ComparisonResult.ToString() == "LeftMissing" ? element.RightName : element.LeftName;
            var parts = element.Elements.ToList();
            var state = element.ComparisonResult.ToString();
            if (parts.Count == 0)
            {
                if (state == "ObjectsIdentical") equal++;
                else if (!state.StartsWith("Folder", StringComparison.Ordinal))
                    rows.Add(Row(name, state, path, element.DetailedInformation ?? ""));
            }
            foreach (var inner in parts) look(inner, path == "" ? name : path + "/" + name);
        };
        look(cpu.Software.CompareToOnline().RootElement, "");
        return Map("tables", new List<object> { Table("online", new[] { "Object", "State", "Path", "Details" }, rows) },
            "files", new List<object>(), "notes", new List<object>(), "equal", equal);
    }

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
            if (whole != null) { whole.Save(); saved = true; }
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

    // -- a new project ------------------------------------------------------

    object Create()
    {
        var parent = new DirectoryInfo(Text("parent"));
        var name = Text("name");
        if (Directory.Exists(Path.Combine(parent.FullName, name)))
            throw new Refusal("CONFLICT", "the folder " + name + " is there already");
        parent.Create();
        Stage("start");
        using (var tia = new TiaPortal(TiaPortalMode.WithoutUserInterface))
        {
            Stage("create");
            var project = tia.Projects.Create(parent, name);
            var type = "OrderNumber:" + Text("order");
            var device = project.Devices.CreateWithItem(type, Text("cpu"), Text("cpu"));
            var cpu = Cpus(project).First();
            var result = (Dictionary<string, object>)Transfer(tia, project, cpu);
            // Kept also when it does not compile, so that the user can see why.
            project.Save();
            result["saved"] = true;
            result["path"] = project.Path.FullName;
            project.Close();
            return result;
        }
    }
}
