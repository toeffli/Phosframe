# 02 – Architektúraterv

Állapot: tervezet · 2026-12-02

## Alapelvek

- **Egy folyamat, több szál.** A UI-szál soha nem blokkol: rögzítés, kódolás, OCR, export, adatbázis háttérszálon / tokio runtime-on fut, üzenetcsatornákon (`crossbeam-channel`) kommunikál.
- **Modulhatár = crate-határ.** Cargo workspace; a UI-tól független crate-ek önállóan tesztelhetők.
- **Nem destruktív modell.** A dokumentum = eredeti bitkép(ek) + objektumlista + szerkesztési napló. Raszteres művelet csak exportkor (és a végleges kitakarásnál) történik.
- **Nincs hálózat alapból.** Hálózati kód csak az opcionális `phosframe-cloud` crate-ben, explicit felhasználói engedéllyel.

## Workspace szerkezet

```
Phosframe/
├─ crates/
│  ├─ phosframe-app        # bináris: ablak, tray, hotkey, navigáció (eframe)
│  ├─ phosframe-ui         # design system: téma, widgetek, ikonok, logó, animációk
│  ├─ phosframe-i18n       # Fluent betöltés, nyelvváltás, rendszernyelv-felismerés
│  ├─ phosframe-capture    # WGC/DXGI/GDI képrögzítés, régió-overlay, ablak/objektum-felismerés (UI Automation), görgetés
│  ├─ phosframe-video      # MF-kódolás, WASAPI hang, webkamera, kurzor/kattintás-effektek, vágó, GIF
│  ├─ phosframe-doc        # dokumentummodell: objektumok, rétegek, előzmények, stílusok, sablonok
│  ├─ phosframe-render     # objektumok raszterizálása (tiny-skia), effektek: árnyék, keret, tépett szél, blur, pixelate
│  ├─ phosframe-vision     # OCR (Windows.Media.Ocr), érzékeny adat szabályok, SUI, háttér-eltávolítás, illesztés (stitch), auto-crop
│  ├─ phosframe-library    # SQLite + FTS5 katalógus, bélyegképek, címkék, gyűjtemények, autosave, helyreállítás
│  ├─ phosframe-export     # PNG/JPEG/BMP/TIFF/WebP/HEIF/GIF/PDF/MP4, DOCX/HTML/MD/PPTX, vágólap, drag-and-drop
│  ├─ phosframe-steps      # Step Recorder: egérhook, UIA-elemnevek, lépésmodell, sablonok
│  ├─ phosframe-integrations # Office COM, Windows Share, nyomtató-rögzítés figyelője
│  └─ phosframe-cloud      # opcionális: OneDrive/SharePoint/Google Drive/Dropbox (feature flag)
├─ i18n/{hu,en,de}/*.ftl  # nyelvi fájlok (app + installer)
├─ installer/             # Inno Setup script, arculati képek, nyelvi fájlok
├─ scripts/               # build, aláírás, csomagolás, képernyőkép-tesztek
└─ docs/
```

## Rétegek és adatfolyam

```
          ┌──────────────── phosframe-app (UI-szál, eframe) ────────────────┐
 hotkey → │ Navigation · Capture overlay · Editor (dock) · Library · Video │
 tray   → │                    ▲ events / ▼ commands                       │
          └───────────────┬──────────────────────────────┬─────────────────┘
                          │ crossbeam channels           │
        ┌─────────────────▼──────┐   ┌───────────────────▼──────────────┐
        │ Capture service        │   │ Job queue (tokio, CPU pool)      │
        │ WGC / DXGI / GDI       │   │ OCR · export · thumbnails ·      │
        │ video pipeline (MF)    │   │ batch · stitch · autosave        │
        └─────────┬──────────────┘   └───────────────┬──────────────────┘
                  ▼                                  ▼
            phosframe-doc  ◄──────────────►  phosframe-library (SQLite)
```

## Dokumentummodell (`phosframe-doc`)

- `Document { id, canvas: Size, layers: Vec<Layer>, assets: Vec<AssetRef>, meta }`
- `Layer { objects: Vec<Object>, visible, locked }`
- `Object { id, kind, transform, style, z, group }` – `kind`: Arrow, Line, Shape, Text, Callout, Step, Stamp, Highlight, Magnify, Blur, Pixelate, **Redact** (végleges), Image, Cursor, Crop, TornEdge, Spotlight…
- Előzmények: parancs-alapú (`Command` trait: `apply/revert`), csoportosított tranzakciók, idővonalas nézet. (A prototípus pillanatkép-alapú, egyszerűsített.)
- **Végleges kitakarás**: exportkor a kitakart pixeleket kitöltő színnel felülírjuk *mielőtt* bármilyen tömörítés futna; a projektfájlban az eredeti bitképet is kitakarjuk („alkalmaz” lépés megerősítéssel), így nem állítható vissza. Teszt: export → pixel-összehasonlítás.

## Rögzítési folyamat

1. Hotkey / tray / lebegő panel → `CaptureRequest { mode, profile }`.
2. Saját ablakok elrejtése (`DWMWA_CLOAK`), majd keret a WGC-ből (minden monitor párhuzamosan).
3. Régió/ablak módban fagyasztott keret egy topmost overlay-ablakon: nagyító, pixelkoordináták, ablak- és UIA-elemkiemelés (`ElementFromPoint`).
4. Eredmény → `Document` → autosave a könyvtárba → szerkesztő megnyitása (vagy profil szerinti kimenet).
5. Görgetős rögzítés: `ScrollPattern` (UIA) vagy szimulált görgetés, képkockák átfedés-keresése (sorhash + NCC), illesztés.

## Teljesítmény-költségvetés

| Művelet | Cél |
|---|---|
| Hotkey → overlay látható | < 120 ms |
| Teljes képernyő 4K → szerkesztő | < 300 ms |
| Szerkesztő interakció | 60–144 FPS, < 4 ms/képkocka |
| Üresjárat | 0 % CPU (eseményvezérelt újrarajzolás) |
| RAM üresjáratban | < 120 MB |

## Hibatűrés

- Autosave 10 mp-enként és minden lezárt művelet után a `%LOCALAPPDATA%\Phosframe\recovery` alá; induláskor helyreállítás felajánlása.
- Pánik → `catch_unwind` a háttérfeladatokban, hibajelentés helyi naplóba; a UI-szál pánikja esetén crash-dump és újraindítás felajánlása.

## Adatvédelem

- Nincs telemetria, nincs automatikus frissítés-ellenőrzés (opcionális, kézi).
- Felhő-hitelesítés csak a Windows Credential Managerben.
- Aktív rögzítés jelzése: tray-ikon piros állapot + rögzítési keret + lebegő időmérő.
