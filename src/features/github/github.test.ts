/** Opening a project from GitHub and going through its versions, with the repository in memory of `mockGithub.ts`. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../../shared/ipc/api";
import { dialogs } from "../../shared/stores/dialogs.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import type { GithubSpot, GithubVersion } from "../../shared/types/github";
import { github } from "./github.svelte";

const programs = () => plc.programs.filter((p) => p.kind === "program").map((p) => p.name);
const titles = () => github.versions.map((v) => v.title);
const oldest = () => github.versions.at(-1)!;

beforeEach(async () => {
  vi.restoreAllMocks();
  vi.spyOn(dialogs, "confirm").mockResolvedValue(true);
  await api.githubUnlink("");
  await github.signIn("ghp_test");
});

/** Two versions on GitHub; the second one has one program more. */
async function twoVersions() {
  await plc.newProject("Pompa");
  await github.publish("pompa", "", true);
  plc.addProgram();
  expect(await github.saveVersion("Druga", true)).toBe(true);
  expect(titles()).toEqual(["Druga", "Pierwsza wersja projektu"]);
}

/** Somebody has sent a version in the meantime. */
async function behindByOne() {
  const status = api.githubStatus;
  vi.spyOn(api, "githubStatus").mockImplementation(async (json) => {
    const res = await status(json);
    if (res.data?.link) res.data.link.behind = 1;
    return res;
  });
  await github.refresh();
}

describe("going to a version", () => {
  it("opens an old one and comes back, and the history stays as it is", async () => {
    await twoVersions();
    const [now, history] = [programs(), titles()];
    await github.goTo(oldest());
    expect(github.error).toBe("");
    expect(programs()).toHaveLength(now.length - 1);
    expect(github.visited?.title).toBe("Pierwsza wersja projektu");
    expect(github.summary).toContain("starsza wersja");
    await github.goToNewest();
    expect(programs()).toEqual(now);
    expect(github.visited).toBeNull();
    expect(titles()).toEqual(history);
    expect(dialogs.confirm).not.toHaveBeenCalled();
  });

  it("makes a version of what is in none before it leaves", async () => {
    await twoVersions();
    plc.addProgram();
    const edited = programs();
    await github.refresh();
    await github.goTo(oldest());
    expect(dialogs.confirm).toHaveBeenCalledOnce();
    expect(titles()[0]).toBe("Zmiany przed przejściem do „Pierwsza wersja projektu”");
    expect(github.versions[0]!.unsent).toBe(true);
    await github.goToNewest();
    expect(programs()).toEqual(edited);
  });

  it("changes nothing when the user says no", async () => {
    await twoVersions();
    plc.addProgram();
    await github.refresh();
    vi.mocked(dialogs.confirm).mockResolvedValue(false);
    const now = programs();
    await github.goTo(oldest());
    expect(programs()).toEqual(now);
    expect(titles()).toHaveLength(2);
  });

  it("keeps edits of an old version as a project of their own", async () => {
    await twoVersions();
    const [now, history] = [programs(), titles()];
    await github.goTo(oldest());
    plc.addProgram();
    const edited = programs();
    await github.refresh();
    expect(github.link?.edited).toBe(true);
    await github.goToNewest();
    expect(programs()).toEqual(now);
    expect(titles()).toEqual(history);
    const copy = plc.projects.find((p) => p.name.includes("na podstawie „Pierwsza wersja projektu”"));
    expect(copy?.programs?.filter((p) => p.kind === "program").map((p) => p.name)).toEqual(edited);
    expect(github.note).toContain(copy!.name);
  });

  it("fetches nothing into an old version that was changed", async () => {
    await twoVersions();
    await github.goTo(oldest());
    plc.addProgram();
    await behindByOne();
    const commit = vi.spyOn(api, "githubCommit");
    await github.pull();
    expect(github.error).toContain("Wróć do najnowszej wersji");
    expect(commit).not.toHaveBeenCalled();
  });

  it("stops when it cannot tell whether something would get lost", async () => {
    await twoVersions();
    plc.addProgram();
    await github.refresh();
    const now = programs();
    vi.spyOn(api, "githubStatus").mockResolvedValue({ ok: false, error: "busy" });
    await github.goTo(oldest());
    expect(programs()).toEqual(now);
    expect(github.error).not.toBe("");
  });

  it("leaves no copy behind when the step is refused", async () => {
    await twoVersions();
    await github.goTo(oldest());
    plc.addProgram();
    await github.refresh();
    const count = plc.projects.length;
    vi.spyOn(plc, "importProjectJson").mockResolvedValue(false);
    await github.goToNewest();
    expect(github.error).not.toBe("");
    expect(plc.projects).toHaveLength(count);
  });

  it("does not take a version that is only looked at for work when it fetches", async () => {
    await twoVersions();
    await github.goTo(oldest());
    await behindByOne();
    vi.spyOn(api, "githubMerge").mockResolvedValue({ ok: true, data: { kind: "up_to_date" } });
    const commit = vi.spyOn(api, "githubCommit");
    await github.pull();
    expect(github.error).toBe("");
    expect(commit).not.toHaveBeenCalled();
    expect(programs()).toHaveLength(2);
  });
});

describe("opening a repository", () => {
  it("says where it has looked when there is no project", async () => {
    await github.open("demo/kod");
    expect(github.unopened).toEqual({ kind: "nothing", repository: "demo/kod", main: "main", branches: ["main", "release/1.0"] });
    expect(github.error).toBe("");
  });

  it("asks which project, and opens it with its history", async () => {
    await github.open("demo/linia");
    const found = github.unopened;
    if (found?.kind !== "choose") throw new Error("no question");
    await github.open("demo/linia", found.spots[1]!);
    expect(github.unopened).toBeNull();
    expect(plc.projectName).toBe("Linia z GitHuba");
    expect(titles()).toEqual(["Z innego komputera"]);
  });

  it("keeps the project that is here as a copy", async () => {
    const spot: GithubSpot = { branch: "main", file: "linia-1/project.plcproj", title: "", at: "" };
    if (!plc.projects.some((p) => p.id === "from-github")) await github.open("demo/linia", spot);
    await api.githubUnlink("");
    await github.open("demo/linia", spot);
    expect(github.error).toBe("");
    expect(plc.projects.some((p) => p.name.startsWith("Linia z GitHuba (przed GitHubem)"))).toBe(true);
    expect(plc.activeProjectId).toBe("from-github");
  });

  it("opens the project that is linked already and does not mix up places", async () => {
    await twoVersions();
    const [id, name] = [plc.activeProjectId!, plc.projectName];
    const project = { json: "", id, name, linked: true, import_problem: null };
    const spot = { branch: "main", file: "project.plcproj", title: "", at: "" };
    vi.spyOn(api, "githubArrive").mockResolvedValue({ ok: true, data: { kind: "ready", project, spot } });
    await plc.newProject("Inny");
    await github.open("demo/pompa");
    expect(plc.activeProjectId).toBe(id);
    expect(github.note).toBe("Masz najnowszą wersję.");
    await github.open("demo/inne");
    expect(github.error).toContain("demo/pompa");
  });

  it("learns which repositories have a project", async () => {
    await github.loadRepositories();
    expect(github.contents["demo/linia"]).toBe("project");
  });
});

it("a version goes into a file", async () => {
  await twoVersions();
  const save = vi.spyOn(api, "githubSaveVersion").mockResolvedValue({ ok: true, data: "C:\\P\\Pompa.plcproj" });
  const version: GithubVersion = oldest();
  await github.saveVersionFile(version);
  expect(save).toHaveBeenCalledWith(plc.activeProjectId, version.id);
  expect(github.note).toContain("Pompa.plcproj");
});
