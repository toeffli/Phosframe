# 05 – UI-prototípus

Cél: a vizuális irány és a kezelési logika kipróbálása a végleges technológián (Rust + eframe/wgpu), nem a végleges alkalmazás.

## Futtatás

- Kész bináris: `Phosframe_prototype.exe` a projekt gyökerében (release build, 11,6 MB, nem kell telepíteni).
- Forrásból: `cd prototype` → `cargo run --release`.

## Ami működik (és ellenőrizve)

| Funkció | Ellenőrzés |
|---|---|
| Egyedi ablakkeret: húzás, dupla katt = maximalizálás, min/max/bezár, átméretezés a széleken | kézi |
| Indítóképernyő (logó kirajzolása, töltősáv), kattintásra átugorható | képernyőkép `06-boot.png` |
| HU/EN/DE futás közbeni váltás (címsor + Beállítások), rendszernyelv-felismerés indításkor | képernyőképek 3 nyelven + `cargo test` (azonos kulcskészlet, paraméteres formázás) |
| Sötét/világos téma, animációk, glow, CRT ki/be, CRT-erősség, felület-méretezés | kézi + képernyőképek |
| **Teljes képernyős rögzítés** (egér alatti monitor), késleltetéssel | önteszt: `capture-ok 2560x1440` |
| **Területkijelölés**: fagyasztott kép, sötétítés, glow-keret, méretcímke, 8× nagyító, koordináta + színkód, Esc = mégse | önteszt: 400×300 pt kijelölés → 500×375 px (125% DPI), mégse → visszaáll; ablakpozíció visszaállítása ellenőrizve |
| **Ablakrögzítés** a nyitott ablakok listájából | kézi |
| Szerkesztő: nyíl, téglalap, ellipszis, szöveg, lépésjelölő (automatikus újraszámozás), kiemelő, pixelesítés-előnézet; kijelölés, mozgatás, törlés, szín, vonalvastagság, szövegszerkesztés | képernyőkép `02-editor-hu.png` |
| Undo/Redo (Ctrl+Z/Y), kattintható előzmény-idővonal, objektumlista | kézi |
| Ctrl+görgő nagyítás, illesztés, gyorsbillentyűk (V A R E T S H P, Del) | kézi |
| Dokkolható, átrendezhető panelek (Vászon / Tulajdonságok / Objektumok / Előzmények) | kézi |
| Eredeti kép vágólapra másolása, mentése PNG-be | kézi |
| Munkamenet-könyvtár bélyegképekkel, kereséssel, megnyitással | kézi |

## Ami szándékosan nincs benne (a felületen jelölve, M-kóddal)

Görgetős rögzítés (M1), globális gyorsbillentyűk (M1), videó (M4), lépésrögzítő (M6), **annotált export** (M2 – a renderelő a végleges szerkesztő része), tartós könyvtár (M3), több monitoron átívelő kijelölés (M1).
A prototípus `xcap`-pel rögzít; a végleges verzió Windows.Graphics.Capture-t használ.

## Ismert korlátok

- Régió-overlay vegyes DPI-jű több monitoron még nincs tesztelve (egy 2560×1440 @125% monitoron tesztelve).
- RAM üresjáratban 167 MB (WS) – a cél < 120 MB, M0-ban optimalizálandó.
- Kurzor nem kerül a képre.

## Öntesztek

```powershell
# vizuális képernyőképek (mintaadatokkal, valódi ablakcímek nélkül) → docs\screenshots
powershell -ExecutionPolicy Bypass -File prototype\scripts\screenshots.ps1
# rögzítési önteszt: fullscreen | region | region-cancel
$env:PHOSFRAME_LOG="$env:TEMP\sl.log"; $env:PHOSFRAME_AUTOCAPTURE="region"; .\Phosframe_prototype.exe
```
