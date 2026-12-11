# Phosframe – fejlesztői dokumentáció

## Előfeltételek

- Windows 11 x64, Visual Studio Build Tools 2022 (MSVC + Windows 10/11 SDK, benne `rc.exe`, opcionálisan `signtool.exe`).
- Rust: a `rust-toolchain.toml` rögzíti a verziót (1.99.1, clippy, rustfmt). A `rustup` első futáskor magától letölti.
- A C-futtatókörnyezet statikusan linkelt (`.cargo/config.toml`: `+crt-static`), így a kész exe-khez nem kell VC++ redistributable.

## Felépítés

| Crate | Feladat |
|---|---|
| `phosframe-app` | Az alkalmazás: ablak, tálca, gyorsbillentyűk, oldalak (Rögzítés, Szerkesztő, Könyvtár, Videó, Lépésrögzítő, Beállítások), rögzítési folyamat, egypéldányos futás, parancssor (`--tray`, fájl). |
| `phosframe-ui` | „Phosphor” design system: paletta, betűk, widgetek, logó, ikonok, programikon (`icon::rgba`, `icon::ico`). |
| `phosframe-i18n` | Fluent-alapú fordítások (`i18n/{hu,en,de}/app.ftl`, a telepítőé `setup.ftl`), futás közbeni nyelvváltás. |
| `phosframe-config` | Beállítások (TOML, atomikus mentés, sérült fájl félretétele), mappák, hordozható mód. |
| `phosframe-capture` | Képernyő-, ablak-, menü- és objektumrögzítés (xcap, DWM, UI Automation), görgetős rögzítés. |
| `phosframe-doc` | Dokumentummodell, raszteres renderelés (tiny-skia), `.phosframe` projekt, képexport (PNG … HEIC, PDF), képműveletek. |
| `phosframe-editor` | Képszerkesztő (eszközök, rétegek, visszavonás, kép panel, OCR panel, okos mozgatás, egyszerűsítés). |
| `phosframe-library` | Könyvtár: SQLite + FTS5 katalógus, bélyegképek. |
| `phosframe-vision` | Klasszikus képelemzés, AI nélkül: Windows OCR, érzékenyadat-szabályok, háttér-eltávolítás, `layout` (objektumfelismerés, egyszerűsítés, lyukkitöltés, körbevágás, illesztés). |
| `phosframe-video` | Felvétel (Windows.Graphics.Capture + Media Foundation), hang (WASAPI), webkamera, dekódolás/kódolás, videószerkesztő pipeline. |
| `phosframe-steps` | Lépésrögzítő (egérhook + UIA), útmutatómodell, `.phosguide`, export: PDF (krilla), DOCX/PPTX (saját OOXML), HTML, Markdown. |
| `phosframe-share` | Integrációk: Office COM (IDispatch), Windows megosztás, szinkronmappák, PDF → kép (nyomtató-rögzítés), HTML megosztási oldal. |
| `phosframe-setup` | A telepítő, az eltávolító és a csomagoló egyetlen exe-ben. |

Az architektúra részletei: [02-architektura.md](02-architektura.md), a funkciók állapota: [03-funkciomatrix.md](03-funkciomatrix.md).

## Gyakori parancsok

```powershell
cargo run --release -p phosframe-app                          # alkalmazás
cargo test --release --workspace                              # egységtesztek
cargo clippy --release --workspace --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1   # teljes kiadás → dist\<verzió>\
```

`build-release.ps1` lépései:
1. Tesztek és clippy.
2. Release build.
3. Licencleltár (`scripts\licenses.ps1`).
4. A telepítendő csomag összeállítása (`target\payload`).
5. `Phosframe_Setup.exe`: a `phosframe-setup.exe --pack <payload> <kimenet>` hozzáfűzi a ZIP-et, annak SHA-256-ját és hosszát.
6. Hordozható ZIP.
7. SHA256SUMS.

Ha a `SIGN_CERT` / `SIGN_PASS` (és opcionálisan a `SIGN_TSA`) környezeti változó be van állítva, a script a `signtool`-lal aláírja a programot, majd a csomagolás után a telepítőt is.

## Telepítő

- A csomag formátuma: `[setup exe][ZIP][SHA-256][hossz u64][SLIPPAY1]`.
  - Az ellenőrzés hibás csomagnál 5-ös kilépési kóddal leáll.
  - A ZIP-bejegyzések időbélyege rögzített, ezért azonos bemenetből azonos bájtok készülnek.
- Felhasználói telepítés a `HKCU` alá kerül, gépszintű a `HKLM` alá. A gépszintű telepítés UAC-cal újraindítja magát, és átadja a választott beállításokat.
- A program mellé kerül egy `install.json` (mit kell visszacsinálni) és egy `uninstall.exe` (a setup csomag nélküli másolata).
- Frissítéskor:
  - a Phosframe `Local\Phosframe.Quit.<pid>` eseményen keresztül kap kilépési kérést, a helyreállító másolat megmarad;
  - a csere `.new` és `.old` mappákkal történik, hiba esetén visszagörget.
- Az eltávolító átmásolja magát a `%TEMP%`-be, és onnan törli a programmappát.
- Tesztelés: a `PHOSFRAME_SETUP_TEST=1` külön azonosítót használ (`PhosframeSetupTest`, `.phosframetest`), így a valódi telepítést nem érinti. Lásd `scripts\smoke-setup.ps1`.

## Tesztelési kampók (csak automatikus tesztekhez)

| Változó | Hatás |
|---|---|
| `PHOSFRAME_INSTANCE` | Külön egypéldány-névtér: a teszt nem zavarja a futó Phosframe-et. |
| `PHOSFRAME_LOG` | Tesztnapló-fájl. |
| `PHOSFRAME_DEV=1` | Fejlesztői elemek release-buildben is: „Fejlesztői verzió” címke, Design system oldal, UI-idő az állapotsorban. Tesztpéldány nélkül is működik. |
| `PHOSFRAME_WINDOW` | Képernyőképhez: a főablak mérete (pl. `1093x576` = 1366×768 @125%). |
| `PHOSFRAME_AUTOCAPTURE` | Önteszt-forgatókönyv: `fullscreen`, `region*`, `scroll`, `series`, `preset`, `lib-redact`, `video`, `vid-export`, `steps`, `print`, `send-share`. |
| `PHOSFRAME_SHOT`, `PHOSFRAME_PAGE`, `PHOSFRAME_LANG`, `PHOSFRAME_THEME`, `PHOSFRAME_DEMO` | Képernyőkép-renderelés (`scripts\screenshots.ps1`). A telepítőnél `PHOSFRAME_SETUP_PAGE`. |
| `portable.flag` az exe mellett | Minden adat a `Data\` mappába kerül. A smoke tesztek így futnak, a felhasználó beállításaihoz nem nyúlnak. |

A tesztek listája és eredményei: [testing.md](testing.md).

## Nyelvi fájlok

- `i18n/{hu,en,de}/app.ftl` az alkalmazásé, `setup.ftl` a telepítőé. A kulcsoknak mindhárom nyelvben egyezniük kell, ezt teszt ellenőrzi.
- A fájlok beágyazódnak az exe-be. A program melletti `i18n\` mappa felülírhatja őket, így fordítás újrafordítás nélkül is javítható.

## Szabályok

- Nincs generatív AI, LLM vagy fizetős AI-szolgáltatás. Minden „okos” funkció klasszikus algoritmus vagy a Windows beépített API-ja.
- Nincs telemetria, és nincs hálózati kód. Adat csak a felhasználó kifejezett műveletére hagyja el a gépet.
- Új függőség csak engedélyezett licenccel jöhet be (`scripts\licenses.ps1` ellenőrzi).
- A változásokat a `CHANGELOG.md`, a `STATUS.md` és a funkciómátrix követi.
