# SlipTöff 1.9.0: a UI/UX-javítások ellenőrzése

Dátum: 2026-12-06
Alap: a kiadott, aláírt 1.9.0 (`dist\1.9.0`), a forrása, összevetve az 1.8.1-gyel és az `UIUX-AUDIT-1.8.1.md` 17 pontjával.
A forráskódot nem módosítottam.

## Eredmény röviden

- **Az 1.9.0 rendben van, kiadható.** A 17 pontból 14 teljesen, 2 részben teljesült, egy pedig (#16, a színek) szándékosan maradt ki. Hibát, ami miatt vissza kellene vonni, nem találtam.
- **A legnagyobb javulás az akadálymentességé.** A képernyőolvasó (Windows UI Automation) a szerkesztő oldalán az 1.8.1-ben 10 nevesített gombot látott, az 1.9.0-ban 50-et, névtelen gomb nélkül. A Beállításokban 114 gomb és 26 kapcsoló van, mindegyik névvel. A fókuszgyűrű Tabbal jól látszik, egérkattintásra nem jelenik meg.
- **Az ablak 1366×768-on 125%-on is elfér,** a mérete és a helye megmarad. Kipróbáltam a mentett helyet, az eltűnt monitort és a teljes méretet is.
- **5 új, kisebb észrevételem van** (lent). Egyik sem sürgős, egy javítócsomagban összegyűjthetők.

| Ellenőrzés | Eredmény |
|---|---|
| SHA256SUMS | 3/3 egyezik |
| Aláírás | exe és setup: `5039…C865`, időbélyeggel (ugyanaz a tanúsítvány, mint eddig) |
| Portable ZIP | teljes, az exe hash-e egyezik a dist exe-vel, termékverzió 1.9.0 |
| `cargo test --workspace` | **147 PASS, 0 FAIL** |
| `cargo clippy --workspace --all-targets -- -D warnings` | tiszta |
| `cargo fmt --check` | tiszta |
| Füsttesztek a kiadott exe-vel | **11/11 PASS** (capture, features, hotkeys, library, print, recovery, scroll, shell, steps, video, viewer), első futásra |
| Képernyőképek | 19 db: HU/DE, sötét/világos, üres állapotok, 6 db 1366×768 @125% ablakban |

## A 17 pont állapota

| # | Pont | Állapot | Amit ellenőriztem |
|---|---|---|---|
| 1 | Fókuszgyűrű és képernyőolvasó-nevek | **kész** | `focus_ring` és `widget_info` a gombokban, ikongombokban, kapcsolókban, a navigációban, a nyelvválasztóban, a rögzítési kártyákon és a színmintákon. Tab-bejárás képernyőképpel, UI Automation-lista (lásd fent). Egér-kattintás nem ad fókuszt, így a gyűrű csak billentyűzetnél jelenik meg. |
| 2 | Tartós, másolható hibaüzenet | **kész** | A hiba bezárásig kint marad, tördel (max. 640 pont széles), van „Másolás” és „Bezárás” gombja. Rögzítés közben keletkezett hiba is megmarad. |
| 3 | Ablakméret és DPI | **kész** | Minimum 900×560. Az induló méret a munkaterület 90%-a, legfeljebb 1440×900, középre. A méret, a hely és a teljes méret mentődik (1 s stabil állapot után). Élőben mérve: a mentett 100,80 / 1000×650 pontosan visszajön, az eltűnt monitoron lévő hely középre kerül, a teljes méret visszaáll. Az 1366×768-as képeken minden oldal használható, a szerkesztő eszköztára két sorba törik. |
| 4 | Fejlesztői elemek | **kész** | A „FEJLESZTŐI VERZIÓ” címke, a Design system menüpont és az „UI x ms” kijelzés csak debug-buildben vagy `SLIPTOFF_DEV=1` mellett látszik. |
| 5 | Üres állapotok | **kész** | Könyvtár (szűrővel és szűrő nélkül külön szöveggel), Képnézegető „Kép megnyitása…” gombbal, Videó. Közös `empty_state` komponens. |
| 6 | Tipográfia | **részben** | Új `theme::font` skála (label 10.5, num 12.5, small 12, body 13.5, title 16), a szegmentált vezérlők sans betűsek. Az alkalmazás oldalai átálltak. A szerkesztő crate-ben (`sliptoff-editor`) még 8 helyen van `mono(11.0)`/`mono(12.0)`, és a panelcímke (`ascii_frame`) is 11-es. |
| 7 | Szerkesztő eszköztár | **kész** | Négy csoport elválasztóval, a 7 ritka eszköz a „…” menüben (kikapcsolható: `feat-editor-more-menu`), a színminták 4×2 rácsban. |
| 8 | Lépésrögzítő export | **kész** | Egy „Exportálás ▾” menü (kikapcsolható), a „Mentés másként…” is keretes gomb. |
| 9 | Rögzítés oldal | **kész** | „Rögzítési beállítások” panel két csoporttal (Időzítés, Terület és görgetés), a monitorlista a „Nyitott ablakok” alatt. |
| 10 | Beállítások | **részben** | Középen rövidített útvonalak tooltippel, a „Megnyitás” másodlagos gomb, a „nincs telepítve” jobb kontrasztú, a beállítások helye nem lóg ki. **A panelek szélessége továbbra is eltér:** a „Mentési mappák” szélesebb a többinél (képernyőkép). |
| 11 | Kontraszt | **kész** | `text3` és a világos `accent_dim` sötétebb/világosabb lett. Új teszt ellenőrzi, hogy minden szövegszín legalább 4,5:1 a háttéren és a panelen, mindkét témában. |
| 12 | Felesleges újrarajzolás | **részben** | Az infó-toast már csak a lejáratkor kér újrarajzolást, a hiba-panel nem kér. **A címsor villogó kurzora miatt viszont az ablak üresjáratban is 250 ms-onként teljesen újrarajzol** (`app.rs` 1724), ha az animációk be vannak kapcsolva. Ezt az eredeti auditban nem neveztem meg, lent új pontként szerepel. |
| 13 | Ismétlődő „offline” felirat | **kész** | Csak az állapotsorban maradt. |
| 14 | Kompakt sáv ikonja | **kész** | Új `Icon::Bar`. Lásd az 5. észrevételt. |
| 15 | Videó képekből | **kész** | „Képenként:” címke, a „Narráció felvétele” tiltva, amíg nincs kép, magyarázó tooltippel. |
| 16 | Kódba írt színek | szándékosan kimaradt | rendben, ahogy a terv is írta |
| 17 | UI-architektúra | nincs teendő | a közös komponensek (`focus_ring`, `empty_state`, `toggle_row`, `theme::font`) bekerültek a `sliptoff-ui`-ba |

## Új észrevételek (kicsik, nem sürgősek)

1. **A Tab-sorrend a címsorban kezdődik, egy láthatatlan elemmel.** Az első Tab a címsor húzófelületére kerül (nincs rajta fókuszgyűrű, tehát „eltűnik” a fókusz). A második a „Bezárás” gombra, onnan jobbról balra halad (teljes méret, kompakt sáv, kis méret, DE, EN, HU), és csak a 9. Tab jut a navigációra. Két Tab és egy Enter bezárja az ablakot (a tálcára). Tab-bejárással, képernyőképekkel ellenőriztem. **Javaslat:** a húzófelület ne legyen fókuszálható (`Sense::click_and_drag()` helyett `Sense::CLICK | Sense::DRAG`, a `FOCUSABLE` bit nélkül), a címsor ablakgombjai pedig kerüljenek a Tab-sorrend végére vagy maradjanak ki belőle (Alt+F4, Win+fel/le helyettesíti őket), így a fókusz a navigációról indul.
2. **Üresjárati újrarajzolás a villogó kurzor miatt** (lásd #12). Másodpercenként 4 teljes képkocka akkor is, ha az ablak a háttérben van. **Javaslat:** villogás csak fókuszált ablaknál, és a következő váltás pontos idejére kérni újrarajzolást (kb. 1,6/s), vagy néhány másodperc után álló kurzor.
3. **Három beépített egui-vezérlő név nélkül jelenik meg a képernyőolvasóban:** a legördülő listák (5 db a Beállításokban), a csúszkák (CRT erősség, felületméretezés, vonalvastagság) és a két sablon-szövegmező. **Javaslat:** `ui.label(...)` + `.labelled_by(label.id)` a sorcímkéhez kötve; a `set_row_label` mintájára ez a `row` segédfüggvényben egy helyen megoldható.
4. **Eltűnt monitor esetén az ablak az alapméretre áll vissza**, nem a mentett méretre (a `WindowGeom::fit` a helyet és a méretet együtt dobja el). Ez elfogadható, de egyszerű javítás: a mentett méretet megtartani, csak a helyet középre tenni.
5. **A kompakt sáv új ikonja hasonlít a „visszaállítás” (restore) ikonra**, és közvetlenül a „teljes méret” gomb mellett áll a címsorban. **Javaslat:** más forma, pl. egy keskeny, lekerekített sáv három ponttal, ablak-körvonal nélkül.

Apróság: 12 forrásfájl sorvége megváltozott (pl. `app.rs`, `bar.rs`, `main.rs`, `widgets.rs` CRLF→LF, `capture_flow.rs`, `steps_page.rs` LF→CRLF). A buildet nem érinti, de a következő diffeket olvashatatlanná teszi (az 1.8.1→1.9.0 diff így 15 000 sornak látszik a valódi 1 200 helyett). Egy `.gitattributes` vagy egységes beállítás megoldja.

## Javaslat

1. Az 1.9.0 maradhat kiadva.
2. Az 5 észrevétel és a két „részben” pont (#6 a szerkesztő crate-ben, #10 panelszélesség) egy következő kis kiadásba gyűjthető. Ha kéred, ezekre is készítek tervet vagy patchet.

## Korlátok

- Narratorral élőben nem hallgattam végig; a képernyőolvasó-neveket a Windows UI Automation API-val olvastam ki, amit a Narrator is használ.
- 4K @200%-ot nem tudtam kipróbálni (egy 2560×1440 @125% monitor van). A számítások és a 1366×768-as szimuláció alapján ott sem várok gondot.
- A hiba-panelt élőben nem tudtam előidézni (nincs rá teszt-kapcsoló); a kódját olvastam át.
