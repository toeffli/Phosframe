# SlipTöff 1.9.2: Codex UI/UX- és stílus-audit, ellenőrizve

Dátum: 2026-12-06
Andor kérésére a Codexszel (codex-cli 0.172, csak olvasási joggal) is lefuttattam egy auditot arról, hogy a megjelenés mindenhol egységes-e. A Codex megkapta az 1.9.2 forrását és 10 friss képernyőképet. Minden találatát ellenőriztem a kódban, a képeken, és ahol lehetett, élőben.

Javítócsomag: `audit-patches\audit-1.9.2-codex-uiux.patch` (11 fájl, +108/−26). A projektre `git apply --check` hibátlan. A javított példányon: `cargo fmt --check` tiszta, **149 teszt PASS** (+1 új), clippy tiszta, release build kész, és képernyőképekkel ellenőrizve.

## Eredmény röviden

- A megjelenés alapja egységes (navigáció, oldalcímek, panelkeretek, kártyák). A Codex 19 pontot talált; **17-et megerősítettem, 1-et elvetettem, 1 részben áll.**
- **Két valódi hiba volt, amit a felhasználó lát:**
  - Kis ablakban a **Videó oldal** és az **üres Lépésrögzítő** alja nem görgethető, így a vezérlők egy része elérhetetlen.
  - A **közös gomb felirata nem követi az állapotszínt.** A zöld elsődleges gombon a szöveg világos, az ikon sötét (kontraszt kb. 1,8:1), és a letiltott gomb felirata aktívnak látszik.
  - Mindkettő javítva a csomagban.
- **A csomag ezen felül 5 kisebb következetlenséget javít:**
  - a „Neon glow” kapcsoló minden gombra hat;
  - az üres Képnézegető nem mutat aktívnak letiltott eszközt;
  - a lépések sorrendje fel/le nyilat kap, nem visszavonás/ismétlés ikont;
  - a világos téma figyelmeztető színe és elsődleges gombja eléri a 4,5:1-et;
  - 4 kódba írt felirat fordítást kap.

## Mi van a csomagban

| # | Pont | Javítás | Ellenőrzés |
|---|---|---|---|
| 1 | Videó oldal és üres Lépésrögzítő nem görget kis ablakban | `ScrollArea` a felvételi oldal és az üres Lépésrögzítő köré (a videószerkesztőnek eddig is volt saját) | 1093×576-os ablakban a UI Automation szerint előtte 0, utána 1 görgetősáv van mindkét oldalon |
| 2 | Gombfelirat színe | `galley_with_override_text_color(…, fg)` a `widgets::button`-ban (az egui `galley()` a színt csak helyőrzőre alkalmazza, ezt a forrásban ellenőriztem) | Képernyőkép: sötét felirat a zöld gombon, mint az ikon |
| 2b | Világos téma: fehér felirat a `#0A8F3C` gombon 4,19:1 | `accent2` → `#088535` (4,75:1) | Új teszt: `primary_button_contrast_is_at_least_4_5`, mindkét témában |
| 5 | Üres Képnézegető: letiltott eszköz aktívnak látszik | `active && enabled` a hívásnál | kód |
| 6 | „Neon glow” ki: gombok tovább derengenek | Kikapcsolt beállításnál a paletta `glow` színe átlátszó (`glow_palette`), a `glow_rect` ilyenkor nem rajzol. Így minden hívó követi a beállítást. A fókuszgyűrű marad. | kód |
| 7 | Világos téma figyelmeztető szövege 3,74:1 | `warning` → `#9A5C00` (≈4,8:1), a kontraszttesztbe felvéve | teszt |
| 8 | Lépések fel/le = visszavonás/ismétlés ikon | Új `Icon::Up` / `Icon::Down` | kód |
| 14 | Kódba írt feliratok | „STEP CAPTURE”, „RECOVER”, „◀ 1 kép / 1 kép ▶”, „OK” helyett HU/EN/DE kulcsok (`steps-help-title`, `video-recover-title`, `vid-one-frame`, `viewer-rename-ok`) | 4 kulcs × 3 nyelv |
| 15 | Angol effektnevek a magyar Beállításokban | „Neon glow” → „Neonfény”, „CRT / scanline effekt” → „CRT-effekt (pásztázó sorok)” | ftl |

## Megerősítve, de nincs a csomagban

Ezek nagyobb átalakítást igényelnek, vagy tervezési döntést. Javaslom egy következő kiadásba.

| # | Pont | Súly | Megjegyzés |
|---|---|---|---|
| 3 | A CRT-csíkozás a szerkesztő vásznára és a Lépésrögzítő képeire is rárajzolódik | P2 | A képen látszik. A Képnézegető már kivétel (1.9.0). Javaslat: a `crt_overlay` hagyja ki a vászon és az előnézetek területét. Ez az elfogadott „Phosphor” arculatot érinti, ezért Andor döntése. |
| 4 | Kis ablakban a tulajdonságpanel csúszkája kilóg, az értékmező nem látszik | P2 | Látszik a képen. A csúszka szélessége kövesse a panelt. |
| 7b | A hosszú német figyelmeztetés kiszorítja a „Nicht stören” gombot a jobb szélre | P3 | Látszik a képen. Keskeny ablakban külön sorba tehető. |
| 9 | A gyorsstílus-minták és a kompakt sáv mikrofongombja csak tooltipet ad, nincs nevük és fókuszgyűrűjük | P2 | kód |
| 10 | „×” jelenti a bezárást és a törlést is (videószerkesztő: klip, fejezet, felirat) | P3 | Javaslat: `Icon::Close` / `Icon::Trash` és `icon_button` névvel. |
| 11–12 | A Videó oldal beállításai jelölőnégyzetek, a Beállításokban kapcsolók. Az értékoszlop máshol kezdődik a Beállításokban és a Dokumentum panelen. | P2 | Közös űrlapsor-komponenssel egységesíthető. |
| 13 | Az üres szerkesztő saját elrendezést használ, nem az `empty_state`-et | P3 | kód |
| 16 | A videó idővonal feliratsávja kódba írt `#3DD6FF`, nem palettaszín | P3 | kód |
| 17–19 | Kódstílus: `.small()` (11,5) és `font::small()` (12) keveredik, sok térköz szám token helyett, a videószerkesztő UI egy 556 soros függvény | P3 | Technikai adósság, nem sürgős. |

## Elvetve vagy pontosítva

- **#14, a magyar „Mentés gomb – kattints ide” felirat a német képen:** ez a csak teszteléshez használt demókép (`demo_annotations`, `SLIPTOFF_DEMO`), felhasználó nem látja. Elvetve.
- **#15, kettőspontos címkék** („Képenként:”, „Blokk a lépés alatt:”): a mező előtt álló, soron belüli címkénél a kettőspont rendben van. Nem változtattam.

## Korlátok

- A Codex nem futtatta az alkalmazást. Én élőben a görgetést, a gombszínt és a képernyőképeket ellenőriztem. A „Neon glow” kikapcsolt állapotáról és a világos téma új színeiről nincs képernyőkép, ezeket a kód és a tesztek igazolják.
- A csomag az 1.9.2 forrására készült.
