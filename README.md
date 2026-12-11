# Phosframe

Professzionális képernyőrögzítő, képszerkesztő és dokumentációkészítő Windows 11-re, Rustban. Offline, fiók, előfizetés, telemetria és generatív AI nélkül.

**Állapot: 2.0.2.** A program 1.9.8-ig SlipTöff néven futott; az átnevezés után az első indítás átveszi a régi beállításokat és a könyvtárat, a telepítő pedig eltávolítja a régi programot. Lásd [STATUS.md](STATUS.md) és [CHANGELOG.md](CHANGELOG.md).

> **English:** Phosframe is an offline screen capture, image editing and step-guide tool for Windows 11, written in Rust. No account, subscription, telemetry or generative AI. The interface is available in Hungarian, English and German. Download it from **Releases**; see the [user guide](docs/user-guide-en.md).
>
> **Deutsch:** Phosframe ist ein Offline-Programm für Bildschirmaufnahme, Bildbearbeitung und Schrittanleitungen unter Windows 11, geschrieben in Rust. Ohne Konto, Abo, Telemetrie oder generative KI. Download unter **Releases**; siehe das [Handbuch](docs/user-guide-de.md).

## Letöltés / telepítés

A GitHub **Releases** oldalán, vagy saját buildnél a `dist\<verzió>\` mappában (a build-script hozza létre):
- `Phosframe_Setup.exe`: telepítő (HU/EN/DE). Telepíthető csak a saját felhasználónak vagy minden felhasználónak, és csendes módban is futtatható.
- `Phosframe_Portable_x64_<verzió>.zip`: hordozható változat.
- `SHA256SUMS.txt`: ellenőrzőösszegek.

Kézikönyv: [magyar](docs/user-guide-hu.md) · [English](docs/user-guide-en.md) · [Deutsch](docs/user-guide-de.md)

## Dokumentáció

| Dokumentum | Tartalom |
|---|---|
| [docs/user-guide-hu.md](docs/user-guide-hu.md) | Felhasználói kézikönyv (EN, DE is) |
| [docs/developer.md](docs/developer.md) | Fejlesztői dokumentáció: felépítés, build, telepítő, teszt-kampók |
| [docs/03-funkciomatrix.md](docs/03-funkciomatrix.md) | Snagit 2026.1 ↔ Phosframe funkciómátrix, állapottal |
| [docs/testing.md](docs/testing.md) | Automatikus tesztek, smoke tesztek, eredmények mérföldkövenként |
| [docs/licenses.md](docs/licenses.md) | Harmadik féltől származó összetevők és licencek |
| [docs/01-technologiai-javaslat.md](docs/01-technologiai-javaslat.md) | Technológiai döntések |
| [docs/02-architektura.md](docs/02-architektura.md) | Architektúra |
| [docs/04-design-system.md](docs/04-design-system.md) | „Phosphor” design system |
| [docs/06-utemterv.md](docs/06-utemterv.md) | Mérföldkövek |
| [docs/07-installer-koncepcio.md](docs/07-installer-koncepcio.md) | Telepítő és terjesztés |
| [docs/screenshots/](docs/screenshots/) | Képernyőképek |
| [docs/audits/](docs/audits/) | Auditok, átnézések és tervek (archívum) |

## Fejlesztés

```powershell
cargo run --release -p phosframe-app
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1
```

Licenc: MIT vagy Apache-2.0 ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
