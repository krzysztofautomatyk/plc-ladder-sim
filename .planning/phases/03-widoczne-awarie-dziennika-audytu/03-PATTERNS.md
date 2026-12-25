# Phase 3: Widoczne awarie dziennika audytu - Pattern Map

**Mapped:** 2026-12-25
**Files analyzed:** 22 (kod i testy: 16, dokumentacja: 6)
**Analogs found:** 22 / 22 (częściowe: patrz "No Analog Found")

Szkielet zapisu i odczytu w `audit.rs` jest w `03-RESEARCH.md` ("Code Examples", Pattern 1-6) i nie jest tu powtórzony. Ścieżki są względem korzenia repozytorium. Wszystkie analogi to pliki śledzone przez git.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `src-tauri/src/audit.rs` (mod + testy) | service | file-I/O | ten sam plik; RESEARCH "Code Examples" | exact |
| `src-tauri/src/commands.rs` (`get_audit_status`, `verify_audit_chain`) | controller | request-response | `commands.rs:401-418, 579-587` | exact |
| `src-tauri/src/lib.rs` (`audit.open`, rejestracja) | config | event-driven (start) | `lib.rs:78-103, 126-167` | exact |
| `src/shared/lib/types.ts` (`AuditStatus`, `AuditProblem`) | model | transform | `types.ts:172-198` | exact |
| `src/shared/lib/api.ts` (`getAuditStatus` + mock) | service | request-response | `api.ts:33-39, 133-135` | exact |
| `src/shared/lib/api.test.ts` | test | request-response | `api.test.ts:23-50` | exact |
| `src/shared/lib/auditText.ts` (nowy) | utility | transform | `plc.svelte.ts:81-96` (`faultText`) | role-match |
| `src/shared/lib/auditText.test.ts` (nowy) | test | transform | `features/ladder/lib/strokeColors.test.ts` | role-match |
| `src/shared/stores/plc.svelte.ts` (`auditStatus`, `watchAudit`, ukrywanie) | store | pub-sub (polling) | `plc.svelte.ts:175, 219-227, 275-289` | exact |
| `src/shared/stores/plc.audit.test.ts` (nowy) | test | event-driven | `plc.runState.test.ts:440-480` | exact |
| `src/features/audit/AuditBanner.svelte` (nowy) | component | request-response | `App.svelte:208-210` + `MemoryAllocationView.svelte:94-101` | role-match |
| `src/features/audit/AuditBanner.test.ts` (nowy) | test | transform (SSR) | `app/UnsavedChangesDialog.test.ts`, `features/memory/MemoryView.test.ts` | role-match |
| `src/features/audit/AuditPanel.svelte` | component | request-response | ten sam plik | exact |
| `src/features/audit/AuditPanel.test.ts` (nowy) | test | transform (SSR) | `features/memory/MemoryView.test.ts` | role-match |
| `src/app/App.svelte` | component | event-driven | `App.svelte:27-34, 207-223` | exact |
| `src/app/app.css` (pasek, `.tia-badge.warn`) | config (style) | — | `app.css` `.fault-banner`, `.tia-badge.fault` | exact |
| `docs/ARCHITECTURE.md`, `docs/SETUP.md`, `README.md`, `SECURITY.md`, `.github/copilot-instructions.md`, `.github/instructions/rust.instructions.md` | config (docs) | — | tabela miejsc w RESEARCH "Dokumentacja" | exact |

Bez zmian: `src-tauri/src/dev_mcp.rs` (patrz niżej), `src-tauri/capabilities/`.

## Pattern Assignments

### `src-tauri/src/audit.rs` (service, file-I/O)

**Imports i typ serde** (`audit.rs:7-18, 33-40`):
```rust
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tracing::{info, warn};
```

**Enum z tagiem** (konwencja projektu dla `AuditProblem`): `#[serde(tag = "type", rename_all = "snake_case")]` jak w `plc/compiler.rs`. RESEARCH Pattern 5 proponuje tag `kind`; pola na drucie zostają w snake_case.

**Testy z plikiem tymczasowym** (`audit.rs:240-255, 303`). To jedyne użycie katalogu tymczasowego w testach Rust; nie ma crate `tempfile` i nie należy go dodawać:
```rust
fn temp_log() -> PathBuf {
    std::env::temp_dir().join(format!("plc_audit_test_{}.jsonl", Uuid::new_v4()))
}
// ...
let _ = std::fs::remove_file(&path);
```
Testy stanów F, U i D-20 potrzebują katalogu: ten sam wzór (`temp_dir().join(uuid)`, `create_dir_all`, na końcu `remove_dir_all`). Nazwy testów opisują zachowanie w snake_case (`missing_log_is_not_an_integrity_failure`, `audit.rs:307`).

Testy do przepisania: `audit.rs:258-313` (używają `load_persisted() -> (usize, bool)`).

---

### `src-tauri/src/commands.rs` (controller, request-response)

**Komenda tylko do odczytu** (`commands.rs:414-418`):
```rust
/// Verify audit hash chain integrity.
#[tauri::command]
pub fn verify_audit_chain(state: State<'_, AppState>) -> CommandResult<bool> {
    CommandResult::ok(state.audit.verify_chain())
}
```
`get_audit_status` ma ten sam kształt: `CommandResult<AuditStatus>`, bez `audit.record` i bez logowania (wołana co 1 s). `verify_audit_chain` przechodzi na `chain_valid()`.

**Import** (`commands.rs:6`): dopisać typ do `use crate::audit::{AuditEntry, AuditReport, AuditTrail};`.

**Koperta** (`commands.rs:39-56`): `CommandResult::ok` / `err` są prywatne w tym module.

**Eksport** (`commands.rs:386-397`): `report()` wywoływane dwa razy, `EXPORT_AUDIT` zapisuje `valid={}` z pierwszego. Po zmianie `report()` oba dostają `chain_valid` z D-11 bez dalszych edycji.

---

### `src-tauri/src/lib.rs` (config, start)

**Miejsce do zastąpienia** (`lib.rs:78-103`):
```rust
if let Ok(dir) = app.path().app_data_dir() {
    let _ = std::fs::create_dir_all(&dir);
    audit.set_log_path(dir.join("audit_trail.jsonl"));
}
let (restored, chain_intact) = audit.load_persisted();
if restored > 0 && !chain_intact {
    audit.record("system", "AUDIT_CHAIN_WARNING",
        "restored audit trail failed integrity verification", memory.program_hash());
}
```

**Rejestracja** (`lib.rs:126-167`): jedna linia `commands::get_audit_status,` w `generate_handler![...]`, obok `commands::verify_audit_chain,` (`lib.rs:147`). Capabilities bez zmian.

**Log błędu w `setup`** (`lib.rs:63-66`): `error!(error = %e, "...")`, pole strukturalne i stały komunikat. Dla audytu teksty i poziomy z tabeli "Logi" w UI-SPEC (WARN).

---

### `src/shared/lib/types.ts` (model)

Analog `types.ts:178-198`: `export interface AuditEntry { ... program_hash: string; }`, pola snake_case jak w Rust. `Option<T>` to `T | null`. `AuditProblem` jako unia dyskryminowana po polu tagu.

---

### `src/shared/lib/api.ts` (service, request-response)

**Wpis w obiekcie `api`** (`api.ts:133-135`):
```ts
getAudit: (limit = 50) => invoke<AuditEntry[]>("get_audit_entries", { limit }),
verifyAudit: () => invoke<boolean>("verify_audit_chain"),
exportAudit: () => invoke<AuditReport>("export_audit_report"),
```

**Mock przed `console.warn`** (`api.ts:33-39`); domyślna gałąź zwraca `data: null`, więc komenda musi mieć własną:
```ts
function mockInvoke<T>(cmd: string, _args?: Record<string, unknown>): CommandResult<T> {
  // Not logged: the store asks twice a second.
  if (cmd === "get_memory_snapshot") {
    return { ok: false, error: "no process image in the browser" };
  }
  console.warn(`[mock] ${cmd}`, _args);
```
Nowa gałąź: `ok: true` ze stanem bez problemów, wstawiona przed `console.warn`.

**Test** (`api.test.ts:23-50`): `vi.stubGlobal("window", {})`, potem `expect(warn).not.toHaveBeenCalled()`.

---

### `src/shared/lib/auditText.ts` (utility, transform; nowy)

**Analog:** czyste funkcje tekstowe w `plc.svelte.ts:81-96`:
```ts
/** One text for a fault, whether a command reply or an event reported it. */
function faultText(code: number, message: string): string {
  const next =
    code === RUNTIME_FAULT_CODE
      ? "press RUN again or restart the app."
      : "fix the cause and press RUN.";
  return `FAULT ${code}: ${message}. Outputs Q cleared: ${next}`;
}

function errorDetail(error: string | null | undefined): string {
  return error ? ` (${error})` : "";
}
```
Moduł w `shared/lib` (styl jak `shared/lib/demoProgram.ts`): nagłówek `/** ... */`, `import type` z `./types`, eksport nazwany, bez dostępu do store. Funkcja zwraca strukturę (tytuł, treść, linie techniczne), żeby pasek i `AuditPanel` renderowały to samo.

**Test:** `import { describe, it, expect } from "vitest";`, `describe` na funkcję, `it` opisujące zachowanie (`strokeColors.test.ts:1-30`); warianty tabelą `it.each` (`api.test.ts:83-103`). `vitest.config.ts` obejmuje coverage tylko `features/ladder/lib`, `elements/_shared/id.ts` i `demoProgram.ts`; rozszerzenie nie jest wymagane.

---

### `src/shared/stores/plc.svelte.ts` (store, polling)

**Stała i flaga "jedno w locie"** (`:82-83, 174-175`):
```ts
/** How often the process image is read while the engine does not run. */
const IDLE_REFRESH_MS = 500;
private refreshInFlight = false;
```

**Interwał ze sprzątaniem** (`:219-227`):
```ts
const refresh = setInterval(() => void this.refreshIdleMemory(), IDLE_REFRESH_MS);
this.unsubs.push(() => clearInterval(refresh));
// ...
destroy() {
  for (const u of this.unsubs) u();
  this.unsubs = [];
}
```

**Ciało odpytania** (`:275-289`):
```ts
private async refreshIdleMemory() {
  if (this.inRun() || this.refreshInFlight) return;
  const { memory, status } = this;
  this.refreshInFlight = true;
  try {
    const res = await api.getMemory(true);
    if (!res.ok || !res.data || this.inRun()) return;
    // ...
  } finally {
    this.refreshInFlight = false;
  }
}
```
Różnice dla audytu (RESEARCH Pattern 7, UI-SPEC): osobna flaga; bez warunku `inRun()`; 1000 ms; pierwsze zapytanie od razu; nieudane zapytanie zostawia pasek i ustawia "stan nieznany"; nigdy nie pisze do `message`. `watchAudit()` poza `init()`, ale dopisuje do tej samej listy `unsubs`. Uwaga: `export_audit_report` i `Refresh` muszą dostać świeży stan także wtedy, gdy zapytanie jest już w locie (nie zwracać po cichu starej wartości przed złożeniem komunikatu eksportu).

**Getter pochodny dla paska** (`:1186-1190`):
```ts
/** The fault text to keep on screen while the engine is in FAULT, else null. */
get faultBanner(): string | null {
  const s = this.status;
  return s?.run_state === "fault" ? faultText(s.fault_code, s.fault_message) : null;
}
```
`auditStatus = $state<AuditStatus | null>(null)` obok pól `:110-170`. Ukryte rodzaje: przypisywać nową wartość albo użyć `SvelteSet` (`:115-116`).

---

### `src/shared/stores/plc.audit.test.ts` (test; nowy)

**Analog:** `plc.runState.test.ts` (mock `../lib/api` przez `vi.mock`, `:25-63`; `freshStore` i sprzątanie, `:100-135`):
```ts
async function freshStore(beforeInit: () => void = () => {}) {
  const { plc } = await import("./plc.svelte");
  const { api } = await import("../lib/api");
  beforeInit();
  await plc.init();
  openStores.push(() => plc.destroy());
  // ...
}
beforeEach(() => { vi.resetModules(); vi.resetAllMocks(); });
afterEach(() => { for (const close of openStores.splice(0)) close(); vi.useRealTimers(); });
```
**Fake timers** (`:440-462`): włączać po imporcie modułów.
```ts
const settle = () => vi.advanceTimersByTimeAsync(0);
const nextRefresh = () => vi.advanceTimersByTimeAsync(500);
await vi.advanceTimersByTimeAsync(499);
expect(api.getMemory).not.toHaveBeenCalled();
await vi.advanceTimersByTimeAsync(1);
```
Dla "jedno w locie": pomocnik `deferred<T>()` z tego samego pliku. Do testu `watchAudit()` wystarczy mock z samym `getAuditStatus`; `init()` nie jest potrzebne.

---

### `src/features/audit/AuditBanner.svelte` (component; nowy) i `src/app/App.svelte`

**Położenie** (`App.svelte:207-211`):
```svelte
<main class="tia-center">
  {#if plc.faultBanner}
    <p class="fault-banner" role="alert">{plc.faultBanner}</p>
  {/if}
  <div class="tia-center-tabs">
```
`<AuditBanner />` idzie między `{/if}` a zakładki. Inaczej niż FAULT: kontener `role="status"` jest w DOM zawsze, `{#if}` tylko w środku.

**Start odpytywania** (`App.svelte:27-34`):
```ts
onMount(() => {
  plc.init();
  const closing = listenCloseRequested(() => void onCloseRequested());
  return () => { void closing.then((stop) => stop()); plc.destroy(); };
});
```
Dodać `plc.watchAudit()` obok `plc.init()`. `init()` jest asynchroniczne i nie jest czekane, więc pierwsze zapytanie o dziennik nie czeka na nie.

**Jasny styl ostrzeżenia** (`MemoryAllocationView.svelte:94-101`, to samo w `SymbolTableView.svelte:62-68` i `ModbusConfigView.svelte:305-311`):
```svelte
<p role="status"
  style="margin:0;padding:8px 12px;background:#fff8e1;font-size:12px;border:1px solid var(--tia-border);border-top:none">
  Unsaved changes: the saved allocation stays in use until you press Save.
</p>
```
Stąd bierze się kolor; wymiary i lewy akcent według UI-SPEC, jako klasa w `app.css` (używana przez pasek i opis stanu w `AuditPanel`). Trzech istniejących pasków nie ruszać.

**Fokus po `Hide`:** `UnsavedChangesDialog.svelte:13-15, 69` pokazuje `bind:this` i `.focus()`. Pasek nie ma referencji do zakładki z `App.svelte`, więc potrzebny jest callback w propsach albo zapytanie o `.tia-center-tabs .tab.active`.

---

### `src/app/app.css`

```css
/* Full text, in every view: the message bar cuts it off after a few words. */
.fault-banner {
  margin: 0;
  padding: 10px 14px;
  background: var(--tia-fault);
  color: #fff;
  font-size: 14px;
  font-weight: 700;
  line-height: 1.4;
  flex-shrink: 0;
}

.tia-badge.fault {
  background: #fde8e8;
  border-color: var(--tia-fault);
  color: var(--tia-fault);
  font-weight: 700;
}
```
Nowe reguły obok nich (`.fault-banner` od ok. `:308`, badge od `:196`). Tokeny `--tia-warn`, `--tia-text`, `--tia-border` (`:5-28`). `.tia-actions` (`:477-481`) ma już `flex-wrap: wrap`.

---

### `src/features/audit/AuditPanel.svelte`

**Do zmiany** (`:11-17, 29-34, 52-61`):
```ts
const [list, verify] = await Promise.all([api.getAudit(100), api.verifyAudit()]);
loading = false;
if (list.ok && list.data) entries = list.data.reverse();
// ...
message = `Exported ${report.entry_count} · chain ${report.chain_valid ? "VALID" : "INVALID"}`;
```
Badge i opis biorą stan z `plc.auditStatus` (import `plc` jak w `App.svelte:8`, ścieżka `../../shared/stores/plc.svelte`), teksty z `auditText.ts`. `verifyAudit` wypada z widoku. Nieudane `getAudit` ma dostać komunikat z UI-SPEC (dziś po cichu). `onMount` z interwałem 5 s (`:37-41`) zostaje.

---

### `AuditBanner.test.ts`, `AuditPanel.test.ts` (SSR; nowe)

**Proste renderowanie** (`UnsavedChangesDialog.test.ts:5-22`):
```ts
import { render } from "svelte/server";
const html = render(UnsavedChangesDialog, {
  props: { labels, onAnswer: vi.fn() },
}).body.replace(/<!--.*?-->/g, "");
expect(html).toContain('role="alertdialog"');
```

**Komponent czytający store** (`MemoryView.test.ts:20-103`): `vi.mock("../../shared/lib/api", ...)` musi zawierać też `listenScanTick`, `listenMemory`, `listenFault`; importy dynamiczne po `vi.resetModules()`, żeby renderer i widok dzieliły runtime:
```ts
const { render } = await import("svelte/server");
const { plc } = await import("../../shared/stores/plc.svelte");
const { default: MemoryView } = await import("./MemoryView.svelte");
```
`onMount` nie działa w SSR: test ustawia `plc.auditStatus` wprost, bez `init()` i `watchAudit()`.

## Shared Patterns

### Błędy na granicy IPC
**Źródło:** `api.ts:21-31`, `commands.rs:39-56`. Wywołujący sprawdza `res.ok`; nie ma `try/catch` w widokach. W `audit.rs` poza testami bez `unwrap` i indeksowania.

### Logowanie
**Źródło:** `audit.rs:87`, `lib.rs:56`. `warn!(error = %e, "...")` ze stałym komunikatem i polami. `LOG_STORE` przyjmuje też `debug`, więc powtórki nie mogą logować niczego.

### Sprawdzenie w prawdziwym oknie (dev MCP)
**Źródło:** `src-tauri/src/dev_mcp.rs:537-585`. Narzędzia: `ui_eval`, `window`, `menu`, `logs`, `plc_state`. Nie ma narzędzia dla audytu i nie trzeba go dodawać:
- `logs` (poziom `warn`/`info`) sprawdza komunikaty z tabeli "Logi" i brak powtórek,
- `ui_eval` czyta DOM (pasek, badge), klika `Hide` i sprawdza `document.activeElement`; funkcja jest synchroniczna i nie czeka na Promise (`:47-49`),
- `window` z `resize` ustawia 1024x700 dla dwóch backstopów z UI-SPEC.

Serwer działa tylko z cechą `dev-mcp` i ustawionym tokenem (`dev_mcp.rs:121-135`). Próby na osobnym `identifier` (RESEARCH Pitfall 8), nigdy na prawdziwym dzienniku.

## No Analog Found

| Element | Rola | Data Flow | Skąd wzór |
|---------|------|-----------|-----------|
| Kolejka `persisted`, dopisywanie do własnego końca, przycinanie | service | file-I/O | RESEARCH "Code Examples", Pattern 2-3 |
| Wstrzykiwanie błędów (`#[cfg(test)] fail_after`, `skip_cut_back`) | test | file-I/O | RESEARCH "Don't Hand-Roll" |
| Logowanie tylko przy przejściu stanu (`set_problem`) | service | event-driven | RESEARCH Pattern 6 |
| Ukrywanie paska per rodzaj z licznikiem `outage` | store | event-driven | UI-SPEC "Kiedy pasek znika i wraca", RESEARCH Pattern 5 |

## Metadata

**Analog search scope:** `src/`, `src-tauri/src/`
**Pattern extraction date:** 2026-12-25
