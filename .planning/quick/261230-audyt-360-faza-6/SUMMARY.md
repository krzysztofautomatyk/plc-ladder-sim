---
status: partial
date: 2026-12-30
---

# Audyt 360°, Faza 6: wydania, podpisy, CRA

| Punkt | Zmiana | Gdzie |
| --- | --- | --- |
| 6.3 | `latest.json` czytany na nowo przed każdą zmianą i sprawdzany na końcu | `release.mjs` |
| 6.3 | wydanie nie powstanie, gdy `npm run licenses` zmieni pliki po sprawdzeniu commita | `release.mjs` |
| 6.3 | hasło klucza dochodzi z Windows do WSL; testy Rust biegną też w Linuksie przed budową | `release.ps1`, `build-linux.sh`, `checks.mjs` |
| 6.3 | podpis (minisign, klucz aktualizacji) przy SBOM i `SHA256SUMS.txt` | `release.mjs` |
| 6.3 | miejsce na certyfikat Windows: zmienna `PLC_SIGN_COMMAND` | `release.mjs` |
| 6.4 | VEX w SBOM z jednego źródła `audit.toml`; `npm run advisories` sprawdza wydane wersje w osv.dev | `vex.mjs`, `advisories.mjs` |

Progi 24 h / 72 h / 14 dni, prywatny kanał zgłoszeń, wspierane wersje i zastrzeżenie znaków Siemensa były już w `SECURITY.md` i `README.md`.

## Czeka na decyzję albo rzecz właściciela

- **Model sprzedaży, EULA, licencje `.lic`, tryb próbny (6.1, 6.2).** Program jest na licencji MIT. Blokada modułów i umowa zależą od decyzji biznesowej i prawnika. Klucz podpisujący
  licencje musi powstać u właściciela. `"private": true` w `package.json` tylko blokuje publikację w npm i nie kłóci się z MIT.
- **Certyfikat Authenticode i Apple (6.3).** Trzeba je kupić.
- **Gotowy, podpisany `TiaBridge.exe` (6.3).** Bez certyfikatu AppLocker zablokuje go tak samo, a zmiana wymaga próby z prawdziwym TIA Portal.
- **Okres wsparcia, rola producenta, e-mail z PGP i `security.txt` (6.4).** To oświadczenia prawne właściciela; `security.txt` wymaga własnej domeny.
- **Telemetria (6.5).** Nie ma serwera, który by ją odbierał, a `docs/PRIVACY.md` obiecuje jej brak. Awarie zapisują się na komputerze i użytkownik wysyła je sam.
- **Codzienne zadanie skanu.** Polecenie jest w `docs/RELEASES.md`; zmianę harmonogramu Windows robi właściciel.

## Nie sprawdzono

Całego wydania (wymaga wypchnięcia) i testów w Linuksie: w WSL nie ma Rust ani WebKit (`scripts/setup-linux.sh`).
