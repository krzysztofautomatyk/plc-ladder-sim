# Phase 3: deferred items

Found during plan 03-04, outside its scope. Nothing here was changed.

- **`Export report` probably saves no file in the desktop app.** `AuditPanel.svelte` downloads a blob through `<a download>` (the same as before the phase, `14ab77e`). No window sets `on_download`, and wry 0.58.2 cancels a download without a handler (`src/wkwebview/navigation.rs`). The message still says `Report exported.` Read from the sources only: not verified in a window, and not checked for the program `Export` button, Windows or Linux.
- **Little room for the ladder in the smallest window.** With the window at 1024x700 the page is 1024x668. With the FAULT banner and the audit warning with a 244-character path the ladder canvas is 71 px high; with a path of the length of a normal installation (85 characters, put into the page for the measurement) it is 140 px.
