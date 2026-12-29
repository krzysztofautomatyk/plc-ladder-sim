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

