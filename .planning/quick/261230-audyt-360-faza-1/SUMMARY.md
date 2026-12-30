---
status: complete
date: 2026-12-30
---

# Audyt 360°, Faza 1: bezpieczeństwo

Każde ustalenie zostało najpierw sprawdzone w kodzie. Fazy 2–6 nie są zaczęte.

| Punkt | Zmiana | Gdzie |
| --- | --- | --- |
| 1.1 | foldery Windows z rejestru `HKLM`, nie ze zmiennych środowiska; mostek TIA: jedna kompilacja naraz, skrót pliku przed każdym użyciem, obcy plik obok = nowy mostek, `stderr` i UTF-8 w błędach, po limicie czasu kończy się też TIA Portal bez okna, które mostek sam uruchomił | `windows.rs`, `tia/bridge.rs`, `tia-bridge/40`, `90` |
| 1.2 | pytanie systemowe przed otwarciem projektu TIA, którego użytkownik tu nie wybrał, i przed zapisem do folderu sieciowego; plików GSD nie szuka się na udziale z cudzego projektu; archiwum czytane strumieniowo, limit 256 MB | `files/trust.rs`, `tia/service/archive.rs` |
| 1.3 | polityka także z rejestru; nowe pola `modbus`, `modbus_writes`, `mcp_operator`, `tia`; działa też przy pobieraniu i instalacji aktualizacji, dodawaniu klienta i porcie MCP, w `dev_mcp` | `policy.rs` |
| 1.4 | usunięty tryb „Silent drop”; `I`, `IW` i rejestry timerów i liczników zawsze tylko do odczytu; jedno żądanie najwyżej 10 s; `MODBUS_STOP`, gdy zmiana portu się nie uda; `identity_fallback` w audycie | `plc/modbus*`, `plc/frame_guard.rs` |
| 1.5 | wartości startowe, sygnały i wizualizacja od AI czekają na „Weź wersję AI”; kolejki osobno dla każdego klienta; jeden mostek naraz, zatrzymywany po czasie; bez ścieżek projektów w `tia_status`; token tylko w `PLC_SIM_TOKEN`, nie w plikach ani w poleceniu; limit połączeń `dev_mcp` | `industrial_mcp/`, `features/mcp/` |
| 1.6 | CSP bez `'unsafe-inline'`, sprawdzana w e2e; otwierane są tylko adresy `https`; token GitHub, którego nie da się zapisać, nie zostawia starego i jest o tym komunikat; nazwy urządzeń Windows w GSD; dopisane rozszerzenie nie nadpisuje pliku; diagnostyka bez nazwy użytkownika i komputera w każdej formie ścieżki | `tauri.conf.json`, `github/`, `files.rs`, `support.rs` |

## Czego nie wdrożono i dlaczego

- **`scan_gate` jako `RwLock` (1.4.3).** Serwer Modbus odpowiada wszystkim klientom w jednym wątku, więc odczyty nie czekają na siebie.
- **Odrzucanie map z zapisywalnym `I` (1.4.2).** Zapisane projekty przestałyby się otwierać. Reguła jest przyjmowana i oznaczana jako chroniona; klient MCP dostaje błąd.
- **Limit archiwum 64 MB (1.2.2).** Odrzuciłby duże, poprawne projekty. 256 MB to największa odpowiedź mostka.
- **Właściciel `policy.json` (1.3.1).** Plik może tylko zabraniać, a kto może go podmienić, może go też usunąć. Pewną drogą jest rejestr.
- **Polityka przy usuwaniu klienta MCP (1.3.3).** Usunięcie odbiera dostęp, więc nie wolno go blokować.
- **Dokładny port w `Host` i limit prób 401 (1.5.1, 1.5.7).** `Host` spoza komputera i każdy `Origin` są odrzucane, połączenie bez tokenu kończy się od razu, a token ma 244 bity.
- **ACL pliku `mcp_config.json` na Windows (1.5.6).** Plik ma tylko skróty tokenów. Na macOS i Linux dostaje `0600`.
- **`certificate_check`, `.gitconfig` i `Access::covers` (1.6.1).** libgit2 nie zna `http.sslVerify` i sam odrzuca zły certyfikat; `set_search_path` wymaga `unsafe`; `covers` przyjmuje tylko dokładny początek `https://github.com/`.
- **Zamiennik `rundll32` (1.6.3).** Uruchamiany pełną ścieżką z rejestru i tylko z adresem `https`; wywołanie Win32 wymaga `unsafe`.

## Granice

- Mostek podmieniony, zanim aplikacja ruszyła, nie zostanie rozpoznany po skrócie: aplikacja nie ma go z czym porównać.
- Zmiana mostka: TIA Portal raz jeszcze zapyta o dostęp.

## Weryfikacja (2026-12-30, Windows 11)

`node scripts/checks.mjs`: wszystko przeszło. Mostek kompiluje się z Openness V17, V18 i V19, a `tia_lab_worker` przeszedł na V19.
Nie sprawdzono: okna systemowe z pytaniami, polityka w rejestrze (wymaga administratora), CSP w prawdziwym oknie WebView2,
zakończenie TIA Portal po 15 minutach, macOS i Linux. Kroki są w `docs/WINDOWS_HANDOFF.md`, krok 6.
