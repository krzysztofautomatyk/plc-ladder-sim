# 261227-rel: podsumowanie

- Pobieranie działało, ale bez żadnego znaku w oknie. Teraz zapis robi `src-tauri/src/desktop.rs`, a okno pokazuje nazwę i przycisk „Pokaż w folderze”. Ten sam plik nie powstaje drugi raz.
- „O programie”: `src/app/AboutDialog.svelte`. Licencje zbiera `npm run licenses`.
- Scalone: PR #1–#5, #7–#9, #11, #13–#15 oraz gałęzie keen-curie (testy na Windows) i sharp-darwin (okres skanu na Windows).
- Niescalone: #6 TypeScript 7 (kontrola frontendu nie przechodzi), #12 bincode 3.0.0 (kontrole Rust nie przechodzą, a zmiana formatu zmieniłaby hash programu).
- Svelte zostaje na 5.56.8: 5.63 zgłasza 80 ostrzeżeń o przestarzałej składni.
- PR #4 miał starszy `serde_json` z trzema podatnościami. Zostaje 1.0.157 z `main`.
- Wydanie: `release.yml` (ręcznie → wersja robocza) i `scripts/local-runner.ps1`.

Sprawdzone: 391 testów Rust, 514 testów frontendu, svelte-check 0/0, clippy, fmt, cargo audit, MSRV 1.88, prawdziwe okno 1024x700.
