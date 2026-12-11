# SlipTöff 1.9.5: ellenőrzés (Claude)

Dátum: 2026-12-08. Módszer: az `audit-master` csomag eszközei (`run-all -Quick` + célzott futtatások) a `dist\1.9.5` aláírt kiadásán.

## Eredmény

**Kiadható.** Új P0/P1 nincs. A master audit F-01…F-11 csomagjai közül minden futásban ellenőrizhető javítás működik. Az audit-1.9.4.patch tételei (K-01…K-07) a forrásban is benne vannak (F-csomagokon keresztül).

| Ellenőrzés | Eredmény |
|---|---|
| SHA256SUMS | 3/3 egyezik (exe `6c196a6a…1c32`) |
| Aláírás | exe + Setup aláírva, időbélyeggel; önaláírt tanúsítvány (ismert) |
| Verzió | 1.9.5 / 1.9.5 |
| fmt / clippy -D warnings | 0 / 0 (a jelenlegi forráson) |
| i18n | nincs hiányzó kulcs a három nyelv között |
| Smoke | 11/11 + setup (37 PASS) + shell 2/2, első futásra, FLAKY nélkül |
| GUI-mátrix | 116 lapkép (HU/EN/DE 1440×900, AS/400, 900×560, maximalizált, videószerkesztővel), egy sem hiányzik |
| Valódi ablakok | sáv, sávmenü, pinmenü, gyorspanel, átkattintható pin: mind megvan, HU és DE/AS/400 |
| Üresjárat | cpu 0–0,17%; a boot után még néhány másodpercig rajzol (~60 képkocka), utána csend |

## A javítások a futó programban

| Csomag | Mit néztem | Eredmény |
|---|---|---|
| F-01 ikonok | Objektumok panel, AS/400, 900×560, DE | az ikonok láthatók (1.9.4-ben üres gombok voltak) |
| F-01/K-06 | gyorsstílus „+” | `Icon::Plus` a forrásban |
| F-03 pin | kitűzött kép helye | 400,365-nél, teljesen a képernyőn (1.9.4: alul 464 px kilógott) |
| F-03 pinmenü | „Átkattintható (Ctrl+Shift…)” sor, HU és DE, 125% | **kifér**, nincs levágás (lásd lent) |
| F-03 első képkocka | sáv és menük f00 képkockája | nincs fehér villanás (fehér arány ≤ 2%, ami a demóképből jön) |
| F-11 videoexport | 900×560, DE és HU, nyitott klippel | az „Als MP4 exportieren…” gomb felül, látható; az idővonal elfér |
| F-07 | Design oldal, keresőmező | lefordított feliratok; a keret látható |

**A pinmenüről:** az előző üzenetemben jeleztem, hogy a pinmenü sora le van vágva. Ez **a Codex előtte–utána képéből** jött, és a 1.9.4-es, illetve a köztes buildre vonatkozott. Az 1.9.5-ön (2560×1440, 125%, egy monitor) HU, EN és DE nyelven is kifér: az ablak 437 px széles, a sor a szegély előtt ér véget. A fejlesztői szálnak nincs teendője vele.

## Megjegyzések (nem hibák)

- A `viewer-info` demókép üres („Kein Bild geöffnet”), mert a hook kép nélkül csak az infópanelt kapcsolja be. Ez az audit eszközének korlátja, nem a programé. A következő csomagváltozatban a sweep egy mintaképet fog átadni.
- Boot alatt kb. 720 képkocka 2 s alatt (~360/s). Ez a monitor frissítési gyakoriságát követi (vsync), csak a boot-animáció idejére.

## Ami nem lett ellenőrizve

Vegyes DPI (egy monitor), felvétel közbeni capture-kizárás, Explorer-újraindítás, smoke-shell terhelés alatt. Ezeket a 08_FIX_PLAN „részben” tételei is nyitva hagyják.
