# 08 – Hiányzó, gyakran használt funkciók (kutatás)

Készült: 2026-12-03. Összevetés alapja: `03-funkciomatrix.md` (ami ott szerepel, akár ✅, akár ○, azt **nem** számoltam hiányzónak).
Kizárva: felhőhöz kötött (megosztási link, feltöltés), generatív AI / LLM, ritkán használt rétegfunkciók.

> **Állapot (2026-12-05, 1.5.0):** mind a 20 funkció elkészült, a #8 kivételével (az beállítás, nem funkció) mind kapcsolható a Beállítások → Funkciók részben, magyarul, angolul és németül. A 2026-12-05-i audit által hiányolt részek is elkészültek: #2 átkattintás, #5 HSL, #12 vonalzó a rögzítési felületen; a #15 szünet már korábban is megvolt. A #11-ből az értesítések automatikus némítása nem megoldható: a Windows ezt programnak nem engedi, helyette emlékeztető és gomb a „Ne zavarjanak” beállításhoz. Részletek: `CHANGELOG.md`, `03-funkciomatrix.md` 9. szakasz.

**Ráfordítás:** S = 1–3 nap · M = 1–2 hét · L = 2+ hét (egy fejlesztő, durva becslés).

**A bizonyítékok súlya** – amit néztem:
- GitHub-issue szavazatok (👍) a Flameshot, ShareX, Greenshot tárolókban – ez a legtisztább „mit akarnak az emberek” jel.
- Felhasználói értékelések: G2 / Capterra (Snagit, 6000+ értékelés, mintavétellel), Product Hunt (CleanShot X, 55 értékelés címkeszámokkal), GummySearch (210 Reddit-említés összesítése), AlternativeTo.
- Gyártói változásnaplók (ShareX, Windows Snipping Tool 2025) – azt mutatja, mit tartottak elég fontosnak beépíteni.
- Szakcikkek (PCWorld, Digital Trends, Setapp). A Setapp és a Scribe/Tango-összehasonlítók érdekelt felek, ezeket gyengébb jelnek vettem.

---

## A. szint – nagy mindennapi haszon, kicsi vagy közepes munka

| # | Funkció | Miért hasznos a mindennapokban | Bizonyíték | Munka |
|---|---|---|---|---|
| 1 | **Kép megnyitása szerkesztésre fájlból és vágólapról** (Ctrl+V a főablakban, „Megnyitás…”, húzd-ide, Explorer „Szerkesztés Phosframe-mel”) | Nem csak saját rögzítést kell jelölni: telefonról küldött kép, kolléga képernyőképe, régi dokumentáció képei. Ez a leggyakoribb „miért kell mégis Paint” helyzet. | Flameshot **#1 legtöbb szavazatú issue** (180 👍, „Option to load existing image and edit it”); Greenshot: „Shortcut open image from clipboard” (10 👍, a tároló 2. legnépszerűbb nyitott kérése) | S |
| 2 | **Képernyőre tűzés (Pin to screen)** – a rögzített kép keret nélküli, mindig felül lévő ablakként marad lent, átlátszóság, nagyítás, átkattinthatóság | Adat átmásolása egyik ablakból a másikba, referenciakép kódolás/űrlapkitöltés közben, két állapot összevetése. A Snipaste lényegében erre épült. | ShareX: „Pin to screen” rögzítés utáni művelet és eszköz; Snipaste fő funkciója; Flameshot 0.6 óta; CleanShot Product Hunt: „The pinning and annotating tools make it a must-have”; Snipping Tool nem tudja | S–M |
| 3 | **Rögzítés utáni gyorsablak** (lebegő bélyegkép a sarokban: másolás · mentés · szerkesztés · tűzés · kihúzás egérrel Outlookba/Teamsbe/Wordbe · bezárás) | Nem kell a főablakba váltani; a legtöbb rögzítés 2 kattintással elintézhető. A kihúzás (drag-out) a leggyorsabb út e-mailbe/chatbe. | CleanShot X legdicsértebb eleme („fantastic Quick Access Overlay” – Setapp; „floating thumbnail” – Product Hunt); a Snipping Tool is értesítés-bélyegképet ad | M |
| 4 | **Rögzítés utáni automatikus műveletek + „utolsó terület újra”** (profilonként: vágólapra / mentés / szerkesztőbe / tűzés / OCR / QR; külön hotkey a legutóbbi régióra) | Ismétlődő munkánál (pl. ugyanaz a dashboard-rész naponta, tesztlépések) egy gomb. A szerkesztett kép automatikusan frissüljön a vágólapon is. | ShareX „After capture tasks” és „Last region” rögzítési mód (34 M letöltés, a fő megkülönböztető); Snagit Capterra-panasz: a szerkesztett kép „don't automatically update the clipboard”; Snagit G2: alapértelmezett mód visszaállítása kérés | M (a meglévő „Custom capture presets” bővítése) |
| 5 | **Képernyő-színpipetta önálló eszközként** (hotkey → nagyító → HEX/RGB/HSL vágólapra, előzmények) | Webes/UI munkában naponta kell színkód; most ehhez rögzíteni kell. Az overlay már mutatja a színkódot, csak külön módba kell tenni. | A Windows Snipping Tool 2025 májusában külön funkcióként adta hozzá; ShareX „Screen color picker”; PicPick; PowerToys Color Picker | S |
| 6 | **QR- és vonalkód-olvasás a képernyőről** (találat → link megnyitása / szöveg másolása) | Wifi-, MFA-, számla-, csomagkövetési QR-kódok PC-n, telefon nélkül. Teljesen offline (pl. `rqrr` crate). | Snipping Tool (Text Actions), ShareX („Scan QR code” rögzítés utáni művelet), CleanShot X OCR menüjében | S |
| 7 | **Szabadkézi toll + radír, ívelt nyíl, betűs/római számozás a lépésekhez** | A gyors „karikázd be” jelölés a leggyakoribb jelölési mód; a betűs (A, B, C) számozás a lépésszámozás mellett kell, ha két független sorozat van egy képen. | Greenshot: „Add curved arrows” (8 👍), „numbered or lettered counter” (6 👍); Snipping Tool Quick markup (toll, radír); Snagit-kívánságlista: kevés alakzat | S |
| 8 | **Fájlnév-sablonok és mentési szabályok** (`{alkalmazás}_{dátum}_{idő}_{számláló}`, előtag, almappa alkalmazás/hónap szerint) | A könyvtáron kívül, Explorerben is megtalálhatók maradnak a képek; csapatban egységes elnevezés. | Snagit Capterra-kérés: „a prefix in the name”; ShareX naming pattern; Snagit-panasz: „hundreds and hundreds of disorganized files” | S |

## B. szint – gyakran használt, közepes munka vagy szűkebb közönség

| # | Funkció | Miért hasznos | Bizonyíték | Munka |
|---|---|---|---|---|
| 9 | **HDR-helyes képernyőkép** (HDR-monitoron ne legyen kifakult/túlexponált a kép; WGC FP16 → tónusleképezés SDR-re) | Windows 11 + HDR monitor ma egyre gyakoribb; ilyenkor a legtöbb eszköz hibás színű képet ad, és ezt a felhasználó nem tudja megkerülni. | ShareX **legtöbb szavazatú issue-ja** (125 👍, „Support HDR screenshots”, 22.0-ban javították); Greenshot „HDR correction?” (14 👍, 2. hely) | M |
| 10 | **Egykattintásos „szépítő” sablon** (háttér, margó, árnyék, lekerekített sarok, arány: 16:9 / négyzet) | Prezentációba, blogba, közösségi médiába kész képek. A mátrixban külön effektek vannak; a hiányzó rész az egy kattintásos előbeállítás. | CleanShot Product Hunt „Screenshot editing” (8 címke: „automatically adds a nice background (padding) and shadow”); Digital Trends 8 kedvenc funkciója között; ShareX „Image beautifier” | S (meglévő effektekre) |
| 11 | **Asztal elrejtése rögzítéskor** (asztali ikonok el, egyszínű/elmosott háttér, értesítések némítása felvétel alatt) | Tiszta kép oktatóanyaghoz, nem látszik a privát asztal; videó alatt nem ugrik fel értesítés. | CleanShot X Product Hunt („hides desktop icons”), Setapp; Snagit Capterra: értesítés/vírusirtó megszakítja a felvételt | S–M |
| 12 | **Vonalzó / pixeltávolság-mérés** a rögzítés overlay-én és a szerkesztőben | UI-fejlesztők, tesztelők, dokumentálók napi eszköze (eltérés jelölése px-ben). | ShareX 22.4 (2026. nov.) új „Ruler” eszköz; Setapp: a CleanShot X gyengéje a „pixel-level tools” hiánya, ebben a Shottr nyer (a Reddit-összesítés 1. helyezettje); PicPick | S–M |
| 13 | **Videófelvétel: szünet/folytatás és összeomlásbiztos mentés** (fragmentált MP4, így áramszünet/összeomlás után sem vész el a felvétel) | A leghosszabb munka (videó) ne vesszen el; szünettel nem kell utólag vágni. | Snagit Capterra: egész felvételek vesztek el, „periodic autosave” kérés; Dubble/Scribe-összehasonlítás: pause/restart vezérlés | S (M4 része legyen) |
| 14 | **Billentyűleütések megjelenítése videóban** (Ctrl+C, Enter… felirat a kép alján) | Oktatóvideóban a néző látja a gyorsbillentyűket; a kattintásnaplóhoz hasonló, már van hookod. | CleanShot X, Camtasia, ShareX egérkiemelő; a Snagit-értékelésekben gyakori panasz, hogy a videószerkesztés gyenge | S–M |

## C. szint – az Anleitung (lépésről lépésre útmutató) kiegészítései

A Scribe/Tango-típusú eszközök nem AI-s funkciói közül ezek a legtöbbször említettek. Ha valamelyik már benne van a készülő Anleitungban, hagyd ki.

| # | Funkció | Bizonyíték | Munka |
|---|---|---|---|
| 15 | **Szünet / folytatás / lépés elvetése felvétel közben** | Dubble-összehasonlítás (ingyenes alapfunkció); Scribe „add, reorder, delete steps” | S |
| 16 | **Automatikus nagyítás/kivágás a kattintás körül** lépésenként (kapcsolható) | Dubble: auto-zoom screenshots; Scribe editor crop | S |
| 17 | **Begépelt szöveg rögzítése lépésként** („Írja be: …”), jelszómezőnél automatikus kitakarással | Scribe: „clicks, keystrokes, and text entries”; Tango Secure Blur | M |
| 18 | **Tipp / Figyelem / Megjegyzés blokkok** a lépések között | Tango „Pins and Nuggets”; Scribe rich text | S |
| 19 | **Útmutatók összefűzése kézikönyvvé** (több felvétel → egy dokumentum, tartalomjegyzékkel) | Scribe Pages; a G2-n Snagit Step Capture-panasz: „too much editing post capture” | M |
| 20 | **Lépések animált GIF-ként** (lépésképek → GIF / rövid MP4) | Tango GIF-export; Snagit G2-kérés: „stills turned into GIFs” | S (a GIF-kódoló M5-ben úgyis kell) |

---

## Már tervezett, de a felhasználói jelek alapján előrébb hoznám

Ezek benne vannak a mátrixban (○), de a kereslet alapján megérik a korai elkészítést:

- **Görgetett rögzítés** – Flameshot 138 👍 (3. legnépszerűbb); a Snagit-értékelésekben a legtöbbet dicsért napi funkció („every day”); CleanShot: „made my life 10000% easier”.
- **Ablak/UI-elem automatikus felismerése terület kijelölésekor** – Flameshot 122 👍; AlternativeTo-panasz: „doesn't detect window regions”; a Snipping Tool „Perfect screenshot” ugyanezt AI-jal csinálja, a Phosframe UIA-val AI nélkül meg tudja.
- **Kurzor a képernyőképen** – Flameshot 123 👍.
- **GIF készítése** – Flameshot 128 👍; több értékelés említi a gyors demókhoz.

## Amit szándékosan kihagytam

- **Feltöltés és megosztási link** (ShareX, CleanShot, Lightshot erőssége): felhőhöz kötött, ellentmond az offline elvnek. Ha egyszer mégis kell, egy opcionális saját szerverre (SFTP/WebDAV) feltöltő bővítmény lehet, nem alapfunkció.
- **AI-s kitakarás, lépésleírás-generálás, hangátírás** (Scribe, Tango, Snipping Tool Perfect screenshot): tiltott kategória; a szabályalapú változatok már a mátrixban vannak.
- **Ritka eszközök** (hash-ellenőrző, ikonkonvertáló, monitorteszt, hálózatfigyelő a ShareX-ből): kevés felhasználó.
- **Mobil/iPad alkalmazás**: a Snagit-értékelésekben kérik, de ez külön termék.

## Javasolt sorrend

1. Gyors nyerők egy kiadásban (mind S): **1, 5, 6, 7, 8**.
2. Ezután a munkafolyamatot átalakító páros: **2 (tűzés) + 3 (gyorsablak)**, majd **4 (automatikus műveletek)**.
3. Videós mérföldkőbe (M4/M5): **13, 14**; az Anleitungba: **15–18**.
4. HDR (**9**), ha a célfelhasználók között sok a HDR-monitor (érdemes a saját gépen is kipróbálni).

## Források

- Flameshot issue-k szavazat szerint: https://github.com/flameshot-org/flameshot/issues?q=sort%3Areactions-%2B1-desc
- ShareX issue-k szavazat szerint: https://github.com/ShareX/ShareX/issues?q=sort%3Areactions-%2B1-desc
- Greenshot issue-k szavazat szerint: https://github.com/greenshot/greenshot/issues?q=sort%3Areactions-%2B1-desc
- ShareX funkciólista és változásnapló: https://getsharex.com/ · https://getsharex.com/changelog · https://getsharex.com/compare/sharex-vs-snipping-tool/
- Snipping Tool 2025 (Color picker, Perfect screenshot): https://blogs.windows.com/windows-insider/2025/05/22/paint-snipping-tool-and-notepad-updates-with-new-features-begin-rolling-out-to-windows-insiders/
- Snipping Tool Quick markup (2025. szept.): https://blogs.windows.com/windows-insider/2025/09/17/paint-snipping-tool-and-notepad-app-updates-begin-rolling-out-to-windows-insiders/
- Snipping Tool QR-kód és emoji: https://www.thurrott.com/windows/302259/snipping-tool-is-getting-emoji-support-and-qr-code-scanning
- CleanShot X értékelések: https://www.producthunt.com/products/cleanshot/reviews · https://www.digitaltrends.com/computing/cleanshot-x-is-my-favorite-mac-utility-here-are-8-features-that-will-convince-you-too/ · https://setapp.com/app-reviews/cleanshot-x-vs-shottr
- Snagit értékelések: https://www.g2.com/products/snagit/reviews · https://www.capterra.com/p/209649/Snagit/reviews/?page=4 · https://www.cryan.com/blog/20250101.jsp
- Reddit-összesítés: https://gummysearch.com/tools/best-products/screenshot-tool/
- AlternativeTo: https://alternativeto.net/software/sharex · https://alternativeto.net/software/snipaste
- ShareX-cikk: https://www.pcworld.com/article/3244905/this-free-screenshot-tool-does-way-more-than-snipping-tool.html
- Scribe/Tango (érdekelt felek): https://dubble.so/compare/scribe-vs-tango · https://scribe.com/library/scribe-vs-tango · https://trainn.co/blog/scribe-vs-tango/
