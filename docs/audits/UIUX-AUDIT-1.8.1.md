# SlipTöff 1.8.1: UI/UX-audit és javítási terv

Dátum: 2026-12-05
Alap: a kiadott, aláírt 1.8.1 portable buildje (futtatva, 16 képernyőkép HU/DE, sötét/világos, üres és demó állapotban, 2560×1440 @125%), valamint a `sliptoff-app` és `sliptoff-ui` forrása.
A forráskódot nem módosítottam. **Ez a dokumentum terv: kódváltoztatás csak Andor jóváhagyása után indul.**

## Összkép

A SlipTöff vizuális identitása erős és egyedi: a Phosphor-téma (fekete-zöld, mono címkék, sarokkeretes panelek, CRT-effekt) következetes, a navigáció egyértelmű, a fő munkafolyamatok (rögzítés → szerkesztő → mentés/küldés) 1–2 kattintásból elérhetők. A HU/DE feliratok nem lógnak ki a gombokból, a világos téma is olvasható.

A 2026-os desktop-elvárásoktól három területen marad el érdemben:

1. **Akadálymentesség és billentyűzet:** a saját gombok, kapcsolók és ikongombok nem rajzolnak fókuszjelet, és nem adnak nevet a képernyőolvasónak (AccessKit).
2. **Hibakezelés:** minden hiba egy 5 másodperces, egysoros toast, amely nem zárható be, nem másolható, és a hosszú útvonalat levágja.
3. **Ablak és DPI:** a minimális ablakméret (1100×700) 1366×768-as kijelzőn 125%-on nagyobb a képernyőnél, és az ablak mérete/helye nem marad meg.

A többi pont kisebb csiszolás. Új függőség, új animáció vagy új vizuális elem egyik javításhoz sem kell.

## Prioritás szerinti problémalista

Jelölés: **P1** = használhatósági/akadálymentességi hiba, **P2** = érezhető minőségi hiány, **P3** = csiszolás.

### P1

| # | Terület | Probléma (amit láttam) | Javaslat |
|---|---|---|---|
| 1 | Akadálymentesség | `sliptoff-ui/src/widgets.rs`: a `button`, `icon_button`, `toggle`, `segmented` nem rajzol fókuszgyűrűt, és nem hív `widget_info`-t. Tabbal lépkedve nem látszik, hol a fókusz; Narrator a ~33 szerkesztő-ikongombot névtelen gombként olvassa. A kapcsolók nincsenek a címkéjükhöz kötve. | Egy közös `focus_ring(ui, resp, &p)` (1 px `accent` keret + a meglévő glow, 4 px sugár) minden saját widgetben, és `resp.widget_info(\|\| WidgetInfo::labeled(...))` a felirattal vagy a tooltip szövegével. A kapcsoló címkéje legyen a kapcsoló része (kattintható is). Kb. 1 fájl, a hívóhelyek nem változnak. |
| 2 | Hibakezelés | Minden hiba (26 hívóhely) egy 5 s-os toast (`app.rs`), `layout_no_wrap`: hosszú útvonal kilóg vagy levágódik; nem zárható be, nem másolható; ha az ablak épp rejtve van (rögzítés közben), a hiba elvész. | A hibák maradjanak kint, amíg a felhasználó be nem zárja (×), a szöveg törjön több sorba, legyen „Másolás” gomb. Rejtett ablaknál a hiba várjon, és a megjelenéskor látsszon. A sikeres/infó toastok maradhatnak 4 s-osak. |
| 3 | Ablak / DPI | `main.rs`: fix 1440×900 induló és 1100×700 minimális méret. 1366×768 @125% esetén a munkaterület kb. 1093×590 logikai pont, tehát az ablak nagyobb a képernyőnél, a gombsor és az állapotsor nem látszik. Méret, hely és maximalizált állapot nem marad meg. | Minimum kb. 960×600; az induló méret a monitor munkaterületének legfeljebb 90%-a; méret/hely/maximalizált állapot mentése a configba (ha a monitor eltűnt, középre). A keskenyebb ablakhoz a Rögzítés oldal kártyarácsa 3 helyett 2 oszlopra törjön. |
| 4 | Kiadott build | A kiadott 1.8.1 címsorában „FEJLESZTŐI VERZIÓ” címke látszik (`chrome.rs:211`, feltétel nélkül), a navigációban a „Design system” oldal, az állapotsorban „UI 0.5 ms” mérés. Ezek fejlesztői elemek, a felhasználónak zavaróak, és bizalmatlanságot keltenek. | Mindhárom csak debug-buildben vagy egy `SLIPTOFF_DEV=1` kapcsolóval látsszon. *(Kérdés lent: szándékos-e a „fejlesztői verzió” jelölés.)* |

### P2

| # | Terület | Probléma | Javaslat |
|---|---|---|---|
| 5 | Üres állapotok | Könyvtár: egyetlen szürke sor („Még nincs…”); Képnézegető: középen egy halvány mondat; Videó „Legutóbbi felvételek”: egy sor; Lépésrögzítő üresen. Egyik sem ad következő lépést. | Egységes `empty_state(ikon, cím, egy mondat, 1 elsődleges gomb)` komponens: pl. Könyvtár → „Új rögzítés”, Nézegető → „Kép megnyitása…”. Nincs illusztráció, csak a meglévő ikon. |
| 6 | Tipográfia | A design system 2 mono méretet ír (12.5 számok, 10.5 címke), a kódban kb. 10 különböző (10–16). A szegmentált vezérlők vegyesek: „nincs 3 s 5 s”, „szabad/fix” mono, „automatikus/kézi”, „Sötét/Világos” sans. A címsor/monitor listák mono-val, a többi lista sans-szal. | Típusskála tokenként (`font::label()`, `font::num()`, `font::body()`…), és a szegmentált vezérlő mindig sans legyen; mono csak számokra, billentyűkre, útvonalakra, címkékre. |
| 7 | Szerkesztő eszköztár | ~33 ikon egy sorban, gyenge csoportosítással; a színminták sorában 1 árva minta tör új sorba; a tulajdonságpanelen sok üres hely. | Csoportok elválasztóval (kijelölés / alakzat / szöveg / effekt / művelet), a ritkán használtak egy „…” menübe, mint a Képnézegetőben. Színminták fix rácsban (pl. 2×6). |
| 8 | Lépésrögzítő | 12 művelet két sorban egyenrangú gombként („Mentés másként…” sima szöveg, a többi keretes), 8 külön export-gomb. | Egy „Exportálás ▾” gomb a formátumokkal (PDF, DOCX, HTML, MD, PPTX, TXT, GIF, MP4); a Mentés/Mentés másként egy csoport. Kevesebb vizuális zaj, ugyanannyi funkció. |
| 9 | Rögzítés oldal | A „Késleltetés” panel nem összetartozó beállításokat gyűjt (menü-rögzítés, kijelölés mérete, görgetési mód, monitorok). A Profilok és Ismétlődő rögzítés panel 1440×900-on a hajtás alatt van. | A panel neve „Rögzítési beállítások” legyen, belül két csoport; a monitorlista a „Nyitott ablakok” mellé kerüljön. |
| 10 | Beállítások | A panelek szélessége eltérő (UI keskeny, Mentési mappák szélesebb, Rendszer teljes); a hosszú útvonalak levágódnak tooltip nélkül; a „Beállítások helye” sor kilóg a panelből (DE-ben is); a „nincs telepítve” chip alacsony kontrasztú; „Megnyitás” szöveggomb a „Tallózás…” keretes gomb mellett. | Egységes panelszélesség; útvonal középen rövidítve (`C:\Users\…\Képek`) teljes tooltippel; a chip `text2`-vel; „Megnyitás” ugyanaz a másodlagos gomb, mint a „Tallózás…”. |
| 11 | Kontraszt | A `text3` (súgószövegek, üres állapotok, állapotsor) sötét témán a háttéren becslésem szerint 4,5:1 alatt van; a világos téma `accent_dim` szövege szintén határeset. | Mérés a tokenekből, és ahol kell, `text3` 1–2 fokozattal világosabb, illetve súgószövegre `text2`. A zöld identitás nem változik. |
| 12 | Teljesítmény | 37 feltétel nélküli `request_repaint()`; a hiba- és infó-toast minden képkockán újrarajzol, amíg látszik. Üresjáratban ez fölösleges CPU/GPU (laptopon akku). A mért UI-idő 0,3–1 ms, tehát a rajzolás gyors, a gond a felesleges képkocka. | Ahol időzítés kell, `request_repaint_after(…)`; animációnál csak amíg fut. Mérés előtte/utána üresjárati CPU-val. |

### P3

| # | Terület | Probléma | Javaslat |
|---|---|---|---|
| 13 | Ismétlés | „Offline működés · nincs telemetria · nincs fiók” az oldalsáv alján és „OFFLINE · NINCS TELEMETRIA” az állapotsorban is. | Csak az állapotsorban maradjon. |
| 14 | Ikon | A kompakt sáv címsorgombja ugyanaz az ikon, mint a Lépésrögzítőé. | Saját ikon (pl. lebegő sáv). |
| 15 | Videó oldal | A „Videó képekből” panel „0 kép” és „3.0 s” mezője címke nélkül áll; a „Narráció felvétele” üres listánál is aktív. | Címkék („Képenként:”), és a gomb tiltva, amíg nincs kép. |
| 16 | Színek | ~50 kódba írt szín a témán kívül, ami a világos témán eltérhet. | Fokozatosan tokenekre cserélni, amikor az adott fájl amúgy is változik. |
| 17 | UI-architektúra | Az oldalak nagyok (`steps_page.rs` 1618, `viewer.rs` 1287, `capture_flow.rs` 1114, `app.rs` 1879 sor), a megjelenítés és az állapot egy függvényben. A közös widgetek viszont már külön crate-ben vannak. | Most nem javaslok átszervezést: a fenti pontok (fókusz, üres állapot, hiba-panel, típusskála) új közös komponensei önmagukban csökkentik az ismétlést. Nagyobb szétbontás csak akkor, ha egy oldal amúgy is átírásra kerül. |

## Amit nem javaslok

- Új animációkat, átmeneteket, árnyékokat vagy dekorációt. A meglévő 120–220 ms-os mozgás és a glow elég; a Beállításokban az „Animációk” kapcsolóval ki is kapcsolható.
- A színvilág, betűtípusok, logó vagy a sarokkeretes panelek megváltoztatását.
- Új UI-keretrendszert vagy függőséget.

## Javítási terv (jóváhagyásra)

Három, egymástól független lépés; mindegyik külön patch, külön tesztelve, képernyőképekkel előtte/utána:

1. **„Alapok” (P1: #1–#4):** fókuszgyűrű és AccessKit-nevek a közös widgetekben; tartós, másolható hiba-panel; ablakméret/hely mentése és kisebb minimum; fejlesztői elemek elrejtése release-ben. Becslés: kb. 5–6 fájl.
2. **„Rend” (P2: #5–#11):** üres állapot komponens; típusskála; szerkesztő-eszköztár csoportok; Lépésrögzítő „Exportálás ▾”; Rögzítés- és Beállítások-oldal rendezése; kontraszt.
3. **„Csiszolás” (#12–#16):** repaint, ismétlés, ikon, videó-címkék, színtokenek.

Ellenőrzés minden lépés után: `cargo test`, `clippy -D warnings`, `fmt`, a 11 füstteszt, képernyőképek HU/EN/DE × sötét/világos, valamint 1366×768 @125% és 3840×2160 @200% ablakméret, Tab-bejárás és Narrator.

## Kérdések Andornak (nem feltételezek)

1. A „FEJLESZTŐI VERZIÓ” címke, a „Design system” menüpont és az „UI x ms” kijelzés szándékosan maradt a kiadott buildben? Ha igen, maradnak, és ezt a pontot kihagyom.
2. Melyik a legkisebb kijelző, amit támogatni kell? (Javaslatom: 1366×768 @125%.)
3. A Lépésrögzítő 8 export-gombja helyett jó-e egy „Exportálás ▾” menü, vagy a gyors egy-kattintásos export fontosabb?
4. A szerkesztő ritkábban használt eszközei mehetnek egy „…” menübe, vagy minden eszköz maradjon látható?
5. Melyik lépéssel kezdjek: csak az 1. („Alapok”), vagy mindhárom egymás után?

## Korlátok

- Csak egy monitoron (2560×1440 @125%) futtattam; a kisebb kijelzőt a kódból és számítással értékeltem.
- Narratorral és valódi Tab-bejárással még nem próbáltam; a megállapítás a widget-kódon alapul (nincs `widget_info`, nincs fókuszrajzolás).
- A kontrasztarányokat a képekről becsültem; pontos mérés a javítás része.
- Rögzítés közbeni állapotokat (overlay, kompakt sáv, tálca) most nem fotóztam.
