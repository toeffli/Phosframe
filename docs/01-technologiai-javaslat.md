# 01 – Technológiai javaslat

Állapot: tervezet, jóváhagyásra vár · 2026-12-02

## Döntés röviden

| Terület | Javaslat | Licenc | Indoklás |
|---|---|---|---|
| Nyelv / toolchain | Rust stable (1.99), `x86_64-pc-windows-msvc`, statikus CRT | – | Követelmény; statikus CRT → nincs VC++ redistributable függőség |
| GUI | **egui / eframe 0.38**; megjelenítő: **OpenGL (glow)** alapból, tartalék **wgpu/DX12** (M0-ban mérve: 71 vs 108 MB privát RAM) | MIT/Apache-2.0 | Hardveres gyorsítás, teljes egyedi rajzolás (glow, ASCII, CRT), gyors iteráció, vászonszerkesztőhöz ideális; a prototípus ezen fut |
| Dokkolható panelek | `egui_dock` 0.23 | MIT | Átrendezhető, menthető szerkesztőpanelek |
| Win32/WinRT API | `windows` crate 0.62 (Microsoft) | MIT/Apache-2.0 | Hivatalos, teljes API-lefedettség |
| Képernyőrögzítés | **Windows.Graphics.Capture** (`windows-capture` crate vagy közvetlen WinRT), tartalék: DXGI Desktop Duplication, GDI (menük/kurzor) | MIT | Leggyorsabb, GPU-alapú, többmonitoros, HDR-képes. A prototípus átmenetileg `xcap`-et használ |
| Videókódolás | **Media Foundation** H.264/HEVC/AV1 hardveres enkóderek (NVENC/QSV/AMF MFT-n keresztül) | Windows része | Nincs FFmpeg → nincs GPL/LGPL kockázat, nincs extra DLL |
| Hang | WASAPI (mikrofon + loopback rendszerhang) a `wasapi` crate-tel | MIT | Natív, alacsony késleltetés |
| Webkamera | Media Foundation Source Reader | Windows része | Natív, nincs extra függőség |
| Képkezelés | `image` 0.25 (PNG/JPEG/BMP/TIFF/GIF/WebP), `tiny-skia` (raszterizálás exporthoz), `fast_image_resize` | MIT/Apache, BSD-3 | Tiszta Rust |
| WebP veszteséges | `webp` crate (libwebp) | BSD-3 | `image` csak veszteségmentes WebP-t ír |
| HEIF/HEIC | **WIC HEIF encoder** (ha a Windows HEVC-bővítmény telepítve), + **AVIF** (`ravif`) tartalékként | Windows / BSD-2 | Lásd nyitott kérdés |
| PDF export | `krilla` | MIT/Apache-2.0 | Modern, betűkészlet-beágyazás, vektoros |
| DOCX / PPTX export | `docx-rs` + saját minimális OOXML-író a PPTX-hez | MIT | Office nélkül is működik |
| OCR | **Windows.Media.Ocr** (beépített, offline) | Windows része | 0 MB extra, HU/EN/DE nyelvi csomaggal. Tartalék: Tesseract 5 (Apache-2.0), opcionális |
| Képfeldolgozás (SUI, háttér-eltávolítás, objektumfelismerés) | saját implementáció + `imageproc` | MIT | Hagyományos algoritmusok (élkeresés, összefüggő komponensek, flood fill, GrabCut-szerű szegmentálás) |
| Adatbázis / könyvtár | SQLite (`rusqlite`, bundled) + FTS5 teljes szöveges kereséshez | MIT / public domain | Gyors, egyfájlos, OCR-szöveg kereshető |
| Projektformátum | `.phosframe` = ZIP (`zip` crate): `manifest.json` + eredeti képek + objektumok JSON-ban | MIT | Veszteségmentes, verziózható, nyitott |
| Lokalizáció | **Fluent** (`fluent-bundle`) `.ftl` fájlok | MIT/Apache-2.0 | Többes szám, nemek, paraméterek; a prototípusban már működik |
| Globális gyorsbillentyűk | `RegisterHotKey` (Win32) | – | Nincs extra függőség |
| System tray | `tray-icon` | MIT/Apache-2.0 | Bevált, Windows 11-kompatibilis |
| Beállítások | TOML (`serde`, `toml`) | MIT/Apache-2.0 | Ember által olvasható |
| Hitelesítőadatok (felhőhöz) | Windows Credential Manager (`keyring` crate / DPAPI) | MIT/Apache-2.0 | Nincs saját jelszótárolás |
| Office-integráció | COM automatizálás (Word, PowerPoint, Outlook) a `windows` crate-tel | – | Helyi, offline; ha nincs Office, a gomb nem jelenik meg |
| Installer | **Inno Setup 6** egyedi arculattal | Inno Setup licenc (ingyenes, kereskedelmi célra is) | Lásd `07-installer-koncepcio.md` |
| Naplózás | `tracing` + napi rotált fájl | MIT | Telemetria nélkül, csak helyben |

## Elvetett alternatívák

| Alternatíva | Miért nem |
|---|---|
| Tauri / WebView2 | Webes renderelés, ~100+ MB WebView-folyamat, gyengébb vászonteljesítmény; Electron-szerű architektúra |
| Iced 0.14 | Jó, de az egyedi vászonszerkesztő, dokkolás és effektek több saját kódot igényelnének |
| Slint | Deklaratív DSL, kevésbé rugalmas egyedi rajzolásnál; licenc-feltételek (royalty-free + attribution) |
| WinUI 3 (windows-rs) | Rustból körülményes XAML-kötés, Windows App SDK runtime-függőség |
| FFmpeg | GPL/LGPL, nagy bináris, külön DLL-ek; a Media Foundation lefedi az igényt |
| RNNoise zajszűrés | Neurális háló → ütközik a „hagyományos hangfeldolgozás” követelménnyel; helyette spektrális kivonás + zajkapu |

## Mért adatok (prototípus, release build, RTX 4070 SUPER, 2560×1440 @125%)

| Mérés | Érték | Cél a végleges verzióban |
|---|---|---|
| Indítástól az első képkockáig + képernyőkép + kilépés | 567 ms | < 400 ms első képkocka |
| EXE méret | 11,6 MB | < 25 MB (OCR/PDF/DOCX nélkül nő) |
| RAM (Working Set / Private) üresjáratban | 167 MB / 376 MB | **< 120 MB WS** – a többség a wgpu/DX12 + NVIDIA-driver foglalása; M0-ban mérjük a GL-backendet és a `wgpu` memória-beállításait |
| CPU üresjáratban (CRT-animáció be) | 1,1 % (összes mag) | < 0,5 %; animáció nélkül újrarajzolás csak eseményre |
| UI-képkocka CPU-ideje | 0,5–0,9 ms | < 2 ms |

## Nyitott technikai kérdések (döntést igényelnek, lásd a döntési kártyát)

1. **HEIF/HEIC**: a HEIC-kódoláshoz a Windows „HEVC Video Extensions” kell (Microsoft Store, nem minden gépen ingyenes). Javaslat: HEIC, ha elérhető; ha nem, AVIF (HEIF-konténer, AV1) automatikus tartalékként, jelezve a felületen.
2. **Felhőintegráció (OneDrive, SharePoint, Google Drive, Dropbox)**: az API-alapú feltöltéshez saját alkalmazásregisztráció (OAuth client ID) kell mindhárom szolgáltatónál. Javaslat: 1. lépés a helyi szinkronmappákba mentés (offline, regisztráció nélkül, már most működőképes megoldás), 2. lépés opcionális OAuth-feltöltés a felhasználó saját client ID-jával.
3. **Snagit-fájlok (.snagx) importja**: zárt formátum. Megvalósíthatósági vizsgálat M3-ban; ha a fájl tartalmaz beágyazott raszterképet, legalább a lapos kép importálható. Annotációk visszafejtését nem ígérjük.
4. **Digitális aláírás**: kódaláíró tanúsítvány nélkül a SmartScreen figyelmeztet. A build-script `signtool`-lépése elő van készítve; a tanúsítvány beszerzése a felhasználó döntése.
5. **Webkamera-háttér AI nélkül**: valódi emberi szegmentálás AI nélkül nem megbízható. Javaslat: chroma key (zöld háttér) + „statikus háttér kivonása” mód (üres háttér rögzítése, majd különbségképzés) + teljes elmosás. Az eltérés a funkciómátrixban dokumentálva.
