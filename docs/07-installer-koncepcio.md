# 07 – Installer- és terjesztési koncepció

> **Döntés (2026-12-02):** saját, Phosframe-stílusú Rust-telepítő készül (lásd lent „Választott megoldás”). Az összehasonlítás referenciaként marad.

## Összehasonlítás

| Szempont | Inno Setup 6 | WiX 4 (MSI) | Saját Rust-installer |
|---|---|---|---|
| Licenc | Ingyenes, kereskedelmi célra is | MS-RL | – |
| Egyedi arculat | Képek, színek, saját oldalak Pascal-scriptből; modern wizard stílus | Korlátozott (MSI UI) | Teljes kontroll |
| HU/EN/DE | Hivatalos fordítások + saját `.isl` | Saját fordítás | Saját |
| Silent / frissítés / eltávolítás | Beépített (`/VERYSILENT`, AppId alapú frissítés, uninstaller) | Beépített | Mindent meg kell írni |
| Kockázat | Alacsony | Közepes | Magas (elevation, rollback, uninstall-regisztráció) |

**Javaslat:** Inno Setup, saját AS/400-arculattal (sötét háttérképek, zöld logó, egyedi üdvözlő- és befejező oldal). Ha a teljesen egyedi, animált telepítőfelület fontosabb, a saját egui-alapú installer is megvalósítható M9-ben, kb. +1 mérföldkőnyi munkával (lásd döntési kártya).

## Telepítő funkciói

- `Phosframe_Setup.exe` (x64), nyelvválasztás az első lépésben (rendszernyelv előre kiválasztva).
- Telepítési útvonal: alapból `%ProgramFiles%\Phosframe` (gépszintű, admin) **vagy** `%LOCALAPPDATA%\Programs\Phosframe` (felhasználói, admin nélkül) – választható.
- Start menü, opcionális asztali parancsikon, opcionális automatikus indulás (`HKCU\...\Run`).
- Fájltársítás: `.phosframe` (saját ikon, „Megnyitás Phosframe-mel”), opcionálisan képformátumokhoz „Szerkesztés Phosframe-mel” helyi menü.
- Opcionális: „Phosframe Printer” virtuális nyomtató (nyomtatásból rögzítés).
- Függőségek: statikus CRT → nincs VC++ redist; WebView nincs; a Windows 11 tartalmazza a WGC/MF/OCR API-kat. OCR-nyelvi csomag hiányában a telepítő felajánlja a `Language.OCR~~~hu-HU` képesség telepítését (admin).
- Frissítés: azonos `AppId` → helyben frissít, a `%APPDATA%\Phosframe` (beállítások) és a könyvtár érintetlen marad; futó példány bezárását kéri (Restart Manager).
- Eltávolítás: Windows „Alkalmazások” listából; kérdés: „Megtartod a felhasználói adatokat és a könyvtárat?” (silent módban alapból megtartja; `/PURGE` kapcsolóval töröl).
- Silent: `Phosframe_Setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TASKS="desktopicon,autostart"`; eltávolítás: `unins000.exe /VERYSILENT`.

## Portable verzió

`Phosframe_Portable_x64.zip`: `Phosframe.exe` + `portable.flag` + `i18n\`. A flag jelenlétében minden adat (beállítás, könyvtár, napló) az exe melletti `Data\` mappába kerül; nincs registry-írás, nincs fájltársítás, nincs autostart.

## Build-folyamat (reprodukálható)

```
scripts/build-release.ps1
  1. rustup toolchain pin (rust-toolchain.toml), cargo build --release --locked
  2. cargo test, cargo clippy -D warnings, cargo deny check (licencek, advisories)
  3. cargo about generate → THIRD-PARTY-LICENSES.html
  4. exe átnevezés: phosframe.exe → Phosframe.exe, verzióerőforrás (winres) beágyazva
  5. [opcionális] signtool sign /fd SHA256 /tr <RFC3161 TSA> Phosframe.exe   ← SIGN_CERT környezeti változó esetén
  6. ISCC.exe installer\phosframe.iss → Phosframe_Setup.exe
  7. [opcionális] installer aláírása
  8. portable ZIP, SHA-256 ellenőrzőösszegek (SHA256SUMS.txt)
```

Az Inno Setup a build-gépen szükséges (fejlesztői eszköz); a végfelhasználónak semmit nem kell telepítenie.

## Megjegyzés az „ö” betűhöz

A `Phosframe.exe` és `Phosframe_Setup.exe` fájlnevek Unicode-ot tartalmaznak; NTFS-en és Windows 11-en ez rendben van. Néhány régebbi eszköz (pl. egyes ZIP-kezelők, parancssori scriptek ANSI kódlappal) hibázhat. Javaslat: a fájlnév marad `Phosframe`, a belső bináris/registry-azonosító ASCII (`Phosframe`).

## Választott megoldás: saját Rust-telepítő (`phosframe-setup`)

- Ugyanaz az egui/wgpu design system, mint az appban (logó-animáció, glow, CRT kapcsoló, HU/EN/DE `.ftl`).
- Egyetlen `Phosframe_Setup.exe`: a telepítendő fájlok tömörítve (zstd) beágyazva; integritás SHA-256-tal ellenőrizve.
- Gépszintű telepítésnél emelt jog csak a telepítő folyamatnak (`requireAdministrator` helyett indításkor kérdez: felhasználói vagy gépszintű mód; gépszintűnél újraindítás `runas`-szal).
- Regisztráció: `Uninstall` registry-kulcs (DisplayName, DisplayIcon, DisplayVersion, Publisher, InstallLocation, EstimatedSize, UninstallString, QuietUninstallString), Start menü parancsikon (`IShellLink`), opcionális asztali ikon, `.phosframe` ProgID, opcionális autostart, opcionális virtuális nyomtató.
- Frissítés: futó példány leállításának kérése (Restart Manager API), atomikus csere (új könyvtár → átnevezés), hiba esetén visszagörgetés; felhasználói adatok (`%APPDATA%`, könyvtár) érintetlenek.
- Eltávolító: a telepített `Phosframe.exe --uninstall` (önmaga törlése késleltetett törléssel / `MoveFileEx` újraindításkor), kérdés az adatok megtartásáról.
- Parancssor: `/S` vagy `--silent`, `--dir <út>`, `--per-user|--per-machine`, `--tasks desktop,autostart,printer`, `--lang hu|en|de`; eltávolítás: `Phosframe.exe --uninstall --silent [--purge]`. Kilépési kódok dokumentálva.
- Napló: `%TEMP%\Phosframe_Setup.log`.
- Build: `scripts/build-release.ps1` → app build → payload csomagolás → setup build → opcionális aláírás mindkét exe-re → portable ZIP → SHA256SUMS.