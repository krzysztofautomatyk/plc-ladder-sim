# Projects on GitHub

View **GitHub** (tree of the project, menu File or `Ctrl+Shift+H`, on a Mac `⇧⌘H`). Git does not have to be installed.
Polish: [GITHUB.md](../GITHUB.md).

## How to use it

1. **Sign in.** Either with the account of the GitHub CLI (`gh`), if the computer has it, or with a token with the scope `repo`.
   The token stays in the keychain of the system (Keychain, Credential Manager, Secret Service).
2. **Send the project.** Give it a name and choose whether the repository is private (it is by default). Repository of a company:
   create an empty one on GitHub and click "Send here" beside it.
3. **Save versions.** The view shows what has changed: programs with their networks before and after, tags, Watch tables, the
   Modbus map. "Save the version and send" does both, "Only save the version" works without the internet.
4. **Fetch changes** from another computer or another person. Different parts are joined by themselves. When both sides have changed
   the same program, tag or table, you choose which version stays. S7 blocks are joined block by block, so the question is only about
   those that both sides have changed. When a newer version comes to GitHub while you choose, the application asks again.
5. **Go from version to version.** The history shows the date, the author and the description. Every version has "Show the changes as
   drawings", "Compare with the present project", "Go to this version" and "Save to a file…". Changes that are in no version become one
   on this computer first. Changes made in an older version that is open stay as a separate project in the list on the
   way back, because in the history they would undo the newer versions. Afterwards a yellow bar has the button "Back to the newest version". The history does not change until you
   save the older version as a new one.
6. **Open the project on another computer** from the list of repositories. Those with a project are marked "project", and the first
   computer shows the name of the right one below the heading of the GitHub view. The application looks for `.plcproj` files on all
   branches and in all folders. The only project on the main branch opens at once. When there are several, or only on other branches, it asks which one to open, and when there is none it says where it has looked
   and what can be done. A project that is on this computer and linked already is opened and fetches the new versions. One that is not
   linked stays beside it as a copy.
7. **Compare** branches, versions or the project that is open in the application ("Compare versions"). The ladder of both sides
   stands side by side: red and `−` is removed, green and `+` added, yellow and `~` changed, `↔` moved. Below a network it says the
   same in words, for example "Time PT: 2 s → 5 s". Networks without changes are folded. The button "Show the changes as
   drawings" leads there from the history and from the changes. S7 blocks stand side by side in the same way: SCL and STL line by line,
   LAD, FBD and GRAPH as drawings with frames around the elements that differ, and the interface, DBs and tags in a table.

Code that was typed in the editor of a block and not saved yet does not belong to the project. The view says so and has a button
**Save the blocks and show the changes**.

Nothing is sent by itself. Saving the project (`Ctrl+S`, Auto Save) makes no version.

A project sends and fetches one branch: the one it was opened from, usually the main one. Other branches can be compared, not changed. Pull requests
and issues are on the page of GitHub. Programs, S7 blocks and tags are compared as drawings; Watch tables, the Modbus map, the memory,
the hardware and the visualization of an import from TIA Portal are only listed.

## Files instead of GitHub

Beside "Open Project" and "Save As", the menu **File** has two commands. **Export a copy of the project** writes the whole project into
one `.plcproj` file, and saving goes on where it did before. **Import a project as a separate one** puts the project of a file beside
the ones that are there. The file of a version from the history opens in the same way.

## Sign-in through the browser

GitHub needs a registered application for it, and the owner of the application has to register it once:
<https://github.com/settings/developers> → *New OAuth App*, any homepage and callback address, then tick *Enable Device
Flow*. Build with the Client ID (it is public, not a secret):

```bash
PLC_GITHUB_CLIENT_ID=<client id> npm run tauri:build
```

Without it the button is not shown; the other two ways work.

## How it works

A repository made by the application has one file, `project.plcproj`, which the application can also open from the disk. Its keys are sorted,
and it leaves out what is not the program: time of saving, layout of the window, the chosen Watch table. Other files of the
repository, such as a README, are never touched. A project from a folder goes back to the same folder.

| Module of `src-tauri/src/github/` | |
| --- | --- |
| `project.rs` | text of the file, differences, joining two versions |
| `repo.rs` | the bare Git repository of a project in the data folder, under `github/`; there are no working files |
| `api.rs` | questions to `api.github.com` |
| `account.rs`, `sign_in.rs` | the token and the ways to get one |
| `arrive.rs` | finding the project in a repository, opening it, and the file of a version |
| `compare.rs` | the branches, and two states of the project side by side |
| `imports.rs` | joining imports from TIA Portal block by block |
| `blocks.rs` | the S7 blocks of both sides, unpacked from the import |
| `problem.rs` | errors as single words; `src/features/github/words.ts` turns them into sentences |
| `commands.rs` | what the window asks for; changes go into the audit trail |

The drawing of a comparison is in `src/features/github/compare/`: `projects.ts` pairs programs, networks and tags,
`elements.ts` the elements of one network (by id, then by content, then by a shared value, so an import with new ids is
still compared), and `NetworkRow.svelte` draws both sides with `LadderNetwork` and its `marks`.

Rules that must stay:

- **Nothing gets lost.** Sending never uses force. Changes that are in no version become one before anything is fetched.
- **The window first, the history second.** A fetched or joined project becomes the last version here (`github_accept`,
  `github_arrived`) only after the window has taken it over. The other way round, a refused question would leave the
  history ahead of the program, and the next version would silently undo the work of somebody else.
- **The token goes only to GitHub.** `Access::covers` checks the address each time, because the settings of Git on the
  computer can redirect it.
- Tests use a folder in place of GitHub and never touch the keychain.
