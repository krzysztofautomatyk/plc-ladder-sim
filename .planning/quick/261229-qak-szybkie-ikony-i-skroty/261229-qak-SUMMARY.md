---
status: complete
date: 2026-12-29
---

# Szybkie ikony i skróty klawiszowe

- **Ikony:** `src/app/shell/QuickAccess.svelte`; polecenia w `src/app/shell/commands.ts`. Cykl zmienia się w pasku stanu.
- **Skróty:** domyślne i zasady w `src/shared/lib/keymap.ts`, wybór użytkownika w `src/shared/stores/keymap.svelte.ts`
  (`localStorage`), okno `src/app/dialogs/ShortcutsDialog.svelte`.
- **Start / Stop:** F5 i Shift+F5 (Windows, Linux), ⌘R i ⇧⌘R (macOS).
- **Czytelność:** `Button`, `FileButton`, `Tabs`, `Field`, `contrast.css`, `look.test.ts`.
- **Górny pasek:** spokojny własny odcień (`--header-*`): Blue 10 w jasnym, Gray 100 w ciemnym motywie; ikony od menu dzieli linia.
- **Naprawione:** ten sam komunikat błędu pokazuje się ponownie po zamknięciu; F5 nie przeładowuje okna także w dialogu.

Sprawdzone: build, vitest (1167), svelte-check 0/0, struktura, e2e (110), zrzuty w obu motywach i w wysokim kontraście.
Nie sprawdzono: skrótów w natywnym oknie (WKWebView, WebView2, WebKitGTK). Rust się nie zmienił.
