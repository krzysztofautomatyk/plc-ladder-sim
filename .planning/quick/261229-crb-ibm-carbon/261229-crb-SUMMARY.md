---
status: complete
date: 2026-12-29
---

# Wygląd aplikacji według IBM Carbon

- **Kolory i ikony:** `scripts/carbon.mjs` (`npm run carbon`) zapisuje `src/app/styles/carbon-themes.css` i
  `src/shared/components/icons/carbon.ts` z pakietów `@carbon/themes`, `@carbon/colors` i `@carbon/icons`.
- **Czcionki:** IBM Plex Sans i Mono w `src/app/styles/fonts.css`, wbudowane w aplikację; CSP bez zmian.
- **Styl:** zmienne w `src/app/styles/base.css` wskazują na `--cds-*`; wspólne klasy według specyfikacji Carbon.
- **Widoki:** jedna skala rozmiarów, bez zaokrągleń, `Icon.svelte` zamiast emoji, zwarte przyciski na paskach.
- **Własne:** LAD, schematy i wizualizacja. Rysunek HMI ma w obu motywach jasne tło, jak wcześniej.

Sprawdzone: build, vitest (1142), svelte-check 0/0, struktura, e2e (94), zrzuty widoków w Chrome.
Nie sprawdzono: wyglądu w natywnym oknie (WKWebView, WebView2). Testów Rust nie uruchamiano, bo Rust się nie zmienił.
Skrypty instalacyjne pakietów IBM (telemetria) są wyłączone w `allowScripts`.
