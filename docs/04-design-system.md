# 04 – Design system: „Phosphor”

Állapot: javaslat, jóváhagyásra vár · a prototípus **Design system** oldala élőben mutatja.
Forrás a kódban: `prototype/src/theme.rs` (tokenek), `prototype/src/widgets.rs` (komponensek).

## Koncepció

AS/400 / IBM 5250 zöld-fekete display group-ok rendezettsége + modern kreatív szoftver (sűrű, sötét, csendes felület, ahol a tartalom a hős).
- A **zöld fény funkció**: csak aktív, kijelölt, fókuszált és elsődleges elemek világítanak. A felület 90%-a semleges, sötét zöldes-szürke.
- Az **ASCII-elemek keretek és címkék**, nem dekoráció: `┤ CÍMKE ├` a panelkeretek tetején, `// SZEKCIÓ` a navigációban, mono státuszsor alul.
- Nem TUI: proporcionális UI-betű (Segoe UI) a szövegnek, monospace (Cascadia Mono) csak címkékhez, számokhoz, státuszhoz, előzményekhez.

## Színtokenek

| Token | Sötét | Világos | Szerep |
|---|---|---|---|
| `bg` | `#080C09` | `#EEF3EF` | Alkalmazás-háttér, címsor, oldalsáv |
| `panel` | `#101812` | `#F8FBF8` | Kártyák, panelek |
| `bg2` | `#17231A` | `#E2EAE3` | Beviteli mezők, inaktív vezérlők |
| `raised` | `#1C2B20` | `#FFFFFF` | Hover-állapot |
| `border` | `#1F3325` | `#CCD9CF` | Keretek, elválasztók |
| `border_strong` | `#2E4A35` | `#A9BEAE` | Hangsúlyos keret, ablakkeret |
| `accent` | `#33FF66` | `#077A33` | Foszforzöld: aktív, fókusz, elsődleges |
| `accent2` | `#00CC44` | `#0A8F3C` | Elsődleges gomb alapállapot |
| `accent_dim` | `#639B70` | `#5C8A66` | Másodlagos kiemelés, ASCII-vonalak |
| `text` | `#E0EDE3` | `#0D1A10` | Elsődleges szöveg |
| `text2` | `#84998A` | `#4E6354` | Másodlagos szöveg |
| `text3` | `#56685B` | `#7D9083` | Halvány / letiltott |
| `warning` | `#FFB000` | `#B26B00` | AS/400-borostyán: figyelmeztetés, „tervezett” jelölés |
| `danger` | `#FF5A4F` | `#C9302C` | Hiba, rögzítés folyamatban |
| `canvas_bg` | `#050806` | `#D5DED7` | Szerkesztővászon háttere |

Finomítások a megadott palettához képest: két új köztes felülettónus (`raised`, `border_strong`), borostyán és piros állapotszín, valamint egy teljes világos paletta, amelyben a zöld a 4,5:1 kontraszt miatt sötétebb (`#077A33`).
Mért kontraszt (WCAG): sötét – `text`/`bg` 16,3:1, `text2`/`panel` 5,9:1, `accent`/`bg` 14,7:1; világos – `accent`/`bg` 4,9:1, `text2`/`panel` 6,2:1. A `text3` (3,0:1) csak letiltott és dekoratív szövegre használható.

## Tipográfia

| Stílus | Betű | Méret | Használat |
|---|---|---|---|
| Display | Segoe UI Semibold | 28 | Oldalcím (ritkán) |
| Title | Segoe UI Semibold | 20–22 | Szekciócím |
| Body | Segoe UI | 13,5 | Alapszöveg, gombok |
| Small | Segoe UI | 11,5 | Segédszöveg |
| Mono | Cascadia Mono | 12,5 | Számok, előzmények, státusz |
| Label | Cascadia Mono, nagybetű | 10,5 | `// SZEKCIÓ`, `┤ KERETCÍM ├` |

A betűket a Windows rendszermappájából töltjük futás közben (nem terjesztjük őket). Ha hiányoznak, az egui beépített betűi lépnek be.

## Térköz, sarkok, mélység

- 4 px rács: 4 · 8 · 12 · 16 · 24 · 32.
- Sarokkerekítés: 4 (chip), 6 (gomb, mező), 10 (kártya, panel).
- Mélység: árnyék helyett **fény**: aktív/hover elemek körül zöld, elmosott „glow” (`Shadow` blur 18), a többi elem lapos, 1 px kerettel.

## Mozgás

| Elem | Időtartam | Görbe |
|---|---|---|
| Hover-átmenet (szín, glow) | 120 ms | lineáris |
| Toggle, aktív állapot | 150–180 ms | lineáris |
| Navigációs jelző csúszása | 200 ms | egui alap |
| Oldalváltás (fade + 10 px csúszás) | 220 ms | ease-out cubic |
| Indítóképernyő (logó „kirajzolása”, töltősáv) | 2,1 s, kattintásra átugorható | – |
| Kártya hover „emelkedés” | 150 ms, −2 px | – |

Mind kikapcsolható a Beállításokban (*Animációk*); kikapcsolva az állapotváltás azonnali, a folyamatos újrarajzolás leáll.

## Effektek

- **Glow**: kikapcsolható (*Neon glow*).
- **CRT**: 3 px-es scanline-ok, lassan guruló „frissítési sáv”, halvány vignetta. Csak sötét témában, erősség állítható, kikapcsolható. Alapértelmezésben a végleges verzióban **kikapcsolva** javaslom (napi többórás munka), a prototípusban bekapcsolva mutatom.

## Logó

`PHOSFRAME` ANSI-shadow stílusú blokkbetűkkel, az **Ö pontjai külön sorban**. Nem karakterként, hanem cellánként rajzolva (teljes blokkok + vékony „árnyék” vonalak), ezért minden DPI-n éles, rés nélküli, és animálható (balról jobbra „kirajzolás” kurzorral). A címsorban a szöveges `▌Phosframe█` (villogó kurzor) változat szerepel.
Alkalmazásikon: 5×7-es blokk-„S” + kurzor a `bg` alapon (a prototípusban kódból generálva; a végleges ICO 16–256 px-es, kézzel finomított).

## Ikonrendszer

31 saját vonalikon, 16 egységes rácson, 1,4 egységnyi vonalvastagság, szögletes végek, „képkeret-sarok” motívum (rögzítés, terület, illesztés). Kódból rajzolva (`paint_icon`), így színezhetők, animálhatók, és nincs külső ikonkészlet-licenc.

## Komponensek (prototípusban kész)

- `ascii_frame` – panel `┤ CÍMKE ├` fejléccel és sarokjelekkel
- `button` – Primary (zöld, glow) / Secondary / Ghost / Disabled
- `icon_button` – eszköztár-gomb aktív glow-val, tooltip
- `toggle` – animált kapcsoló
- `chip` – mono státuszcímke (`M2`, `REC ●`, `PROTOTÍPUS`)
- Navigáció csúszó aktív jelzővel, egyedi címsor (húzás, dupla katt = maximalizálás, saját min/max/bezár, átméretezés a széleken)
- Dokkolható szerkesztőpanelek (`egui_dock`, a témához igazítva)
- Régió-overlay: sötétítés, glow-keret, méretcímke, 8× nagyító pixelrácson, koordináta + színkód

## Képernyőképek

`docs/screenshots/` – a `prototype/scripts/screenshots.ps1` generálja (a valódi ablaklista helyett mintaadatokkal).
