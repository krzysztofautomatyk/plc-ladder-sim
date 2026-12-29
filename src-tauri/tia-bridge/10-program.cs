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

