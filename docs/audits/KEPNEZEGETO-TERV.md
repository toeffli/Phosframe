# Képnézegető: átdolgozási terv (jóváhagyásra)

Alap: az 1.9.5 futó programja valódi képekkel (HU/DE, 1440×900 és 900×560), és a kód (`crates/sliptoff-app/src/app/viewer.rs`). Látványterv: `audit-master\out\viewer-plan\mockup.png`.

## Mi zavaró most

| # | Probléma | Hatás |
|---|---|---|
| 1 | 13 egyforma, felirat nélküli ikongomb egy sorban, csoportosítás nélkül. A Törlés a Másolás mellett van. | Nehéz megtalálni, mi mire való; könnyű mellényúlni. |
| 2 | Kétértelmű ikonok: a „100 %” nagyító, a „Bélyegképsáv” a Könyvtár ikonja, az „Illesztés” keretikonja hasonlít a teljes képernyőhöz. | A felhasználó tooltip nélkül nem tudja. |
| 3 | A kapcsolók (Adatok, Bélyegképsáv) ugyanúgy néznek ki, mint a műveletek. | Nem látszik, mi kapcsol be panelt és mi csinál valamit. |
| 4 | 900×560-on az eszköztár két sorba törik: a fájlnév és a nagyítás a második sorba esik. | Rendezetlen, ugrál. |
| 5 | Nagyítani csak görgővel vagy billentyűvel lehet. Nincs −/+ és %-választó. | Egérrel nehéz pontos nagyítást beállítani. |
| 6 | A képen nincs lapozónyíl. | A megszokott „kép szélére kattintás” hiányzik. |
| 7 | A balra forgatás, a tükrözés és a „Forgatás mentése a fájlba” a „…” menüben van; az elforgatott, de nem mentett kép semmit nem jelez. | A felhasználó azt hiheti, hogy a forgatás mentve van, vagy nem találja a mentést. |
| 8 | Info-panel: a mappa útja szó közben törik; a cím „ADATOK ÉS EXIF (I)” a gyorsbillentyűt is tartalmazza. | Csúnya, nehezen olvasható. |
| 9 | A bélyegképsáv balra tapad. | Sok képnél az aktuális kép a szélre kerülhet. |
| 10 | Az állapotsor a szerkesztő adatait mutatja („SlipTöff_demo · 8 objektum”) a nézegető lapon is. | Félrevezető. |

## Javasolt változások (egy csomag, „V-01”)

1. **Eszköztár csoportokban, elválasztókkal:** Megnyitás | ‹ 1 / 5 › | − 23 % ▾ + · Illesztés · 1:1 | ↺ ↻ | Diavetítés · Teljes képernyő — jobbra: **„Szerkesztés”** feliratos fő gomb, Másolás, Törlés (piros hover, elválasztva), „⋯”, majd a két panelkapcsoló feliratos toggle-ként („Adatok”, „Bélyegképek”).
2. **Keskeny ablakban nincs sortörés:** ami nem fér ki, a „⋯” menübe kerül (prioritási sorrend szerint).
3. **Fájlnév-sor** az eszköztár alatt: név + méret + fájlméret + formátum.
4. **Nagyítás:** −/+ gomb, %-menü (Illesztés, 50, 100, 200, 400 %), jelvény a kép sarkában (mint a szerkesztőben).
5. **Lapozónyilak a kép két szélén**, egér fölé vitelekor.
6. **Mentetlen forgatás sávja** a kép tetején: „Elforgatva 90° — a fájl még nem változott · Mentés a fájlba · Visszaállítás”. A balra forgatás is kikerül az eszköztárra.
7. **Info-panel:** cím „ADATOK”, a mappa középen rövidítve (teljes út tooltipben), „Megjelenítés a mappában” link, EXIF külön blokkban, ha van.
8. **Bélyegképsáv** középre igazítva.
9. **Állapotsor** a nézegető lapon: „KÉPNÉZEGETŐ · 1 / 5 · 23 %”, jobbra a fő billentyűk; a „?” billentyű-súgót nyit.
10. **Új ikonok mindkét készletben** (vonalas + AS/400 12×12): ZoomIn, ZoomOut, ActualSize (1:1), RotateLeft, Strip (bélyegképsáv). A teljes képernyő és az illesztés ikonja jól elkülönül.

Nem változik: a billentyűparancsok (minden mostani megmarad), a lapozás, a diavetítés, a törlés megerősítése, a teljes képernyős mód.

## Megvalósítás

- **Fájlok:** `app/viewer.rs` (eszköztár, vászon-overlay, info, sáv), `app/chrome.rs` (állapotsor), `sliptoff-ui/src/widgets.rs` + `pixel_icons.rs` (5 új ikon), `i18n/{hu,en,de}/app.ftl` (kb. 15 új kulcs).
- **Méret:** kb. 350–500 sor.
- **Tesztek:** unit (eszköztár-elemek priorítás szerinti elrejtése adott szélességnél; mentetlen állapot), a `smoke-viewer` 9/9, új sweep-képek (`tools\viewer.ps1`) HU/EN/DE × 1440×900 / 900×560 × AS/400 előtte–utána.
- **Forma:** patch az `audit-patches\` alá, ahogy eddig; a fejlesztői szál teszi be.
- **Elfogadás:** egyik méreten és nyelven sem tör két sorba; minden ikon látható mindkét készletben; a mentetlen forgatás látszik; smoke és tesztek zöldek.
