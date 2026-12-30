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
            Started(tia);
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
