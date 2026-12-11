# 03 – Snagit–Phosframe funkciómátrix

Referencia: Snagit **2026.1.0** (2026. február) – techsmith.com/snagit/features és /whats-new (lekérve 2026-12-02; az ennél újabb kiadásokat nem vizsgáltam).
Jelölések: **AI** = a Snagitban AI-alapú · **Felhő** = TechSmith/külső felhőhöz kötött · **Mac** = Snagitban csak Macen · ✅ = prototípusban működik és tesztelve · ◐ = prototípusban részben · ○ = tervezett · ⚠ = eltérés / döntés kell.

M-kódok: lásd `06-utemterv.md`.

## 1. Képernyőkép-rögzítés

Állapot 0.2.0 (M1) után. ✅ = elkészült és automatikus teszt ellenőrzi · ◐ = elkészült, csak részben tesztelve

| Snagit funkció | Phosframe megoldás | Eltérés | M | Állapot |
|---|---|---|---|---|
| Teljes képernyő | Az egérmutató alatti monitor, a teljes virtuális asztalról vágva | – | M1 | ✅ |
| Terület (Region) | Fagyasztott overlay a teljes virtuális asztalon, 8× nagyító, koordináta + színkód | – | M1 | ✅ |
| Ablak | Rámutatás + kattintás az overlay-en (DWM-keret, árnyék nélkül), ablaklista, gyorsbillentyű az egér alatti ablakra | – | M1 | ✅ |
| Object capture | Shift + rámutatás: UI Automation elemek (gombok, panelek, listák) háttérben felderítve | – | M1 | ✅ |
| Menu capture | Nyitott (lépcsőzetes) előugró menük együtt, visszaszámlálással; overlay-en is kijelölhetők | – | M1 | ◐ kódban kész, kézi teszt kell |
| Pixelpontos kijelölés, exact dimensions | Nyilak: 1 px (Shift: 10 px), Enter: kezdő/végpont; fix W×H méret | – | M1 | ✅ |
| Multiple areas (Win) | Ctrl + húzás gyűjti a területeket, egy képen, eredeti elrendezésben, átlátszó háttérrel | – | M1 | ✅ |
| Többmonitoros támogatás | Az overlay a teljes virtuális asztalt lefedi | Vegyes DPI még nincs tesztelve (1 monitor elérhető) | M1 | ◐ |
| Scrolling capture (auto + kézi, függőleges/vízszintes) | Szintetikus görgetés vagy kézi görgetés mintavétele, soraláírás-alapú illesztés, ragadós fejléc/lábléc felismerése | – | M1 | ✅ |
| Time delay | 0/3/5/10 mp + profilonként 0–60 mp | – | M1 | ✅ |
| Time-lapse (Win) / ismétlődő rögzítés | Időköz + darabszám (0 = leállításig), automatikus mentés, közben tálcán | – | M1 | ✅ |
| Kurzor rögzítése | Valódi egérmutató-kép (alfa, régi monokróm kurzorok is) a képre rajzolva, beállítható | – | M1 | ✅ |
| Edit cursor (mozgatás/törlés utólag) | Kurzor külön objektumként | – | M2 | ○ |
| Custom capture presets | Profilok: mód, késleltetés, kimenet, saját gyorsbillentyű | – | M1 | ✅ |
| Custom keyboard shortcuts | Globális gyorsbillentyűk, módosítható, ütközésjelzés („FOGLALT”) | A Windows Kivágóeszköz lefoglalhatja a Print gombot | M1 | ✅ |
| System tray, gyorsrögzítő lebegő panel | Tray-menü, mindig felül lévő lebegő panel | – | M1 | ✅ |
| Automatikus mentés, vágólap | Beállítható mappába PNG; opcionális vágólap | – | M1 | ✅ |
| Printer capture (Win) | „Phosframe Printer” (Microsoft Print to PDF illesztő + fájlport) → postaláda → oldalanként rögzítés | Telepítéshez rendszergazdai jog | M8 | ✅ (importálás tesztelve; telepítés élőben nem) |
| Webcam képrögzítés (Mac) | Webkamera-állókép | Snagitban csak Mac | M4 | ○ |
| Capture info (OS, dátum, alkalmazás) | Metaadat-blokk objektumként | – | M2 | ○ |
## 2. Videó

Állapot 0.5.0 után.

| Snagit funkció | Phosframe megoldás | Eltérés | M | Állapot |
|---|---|---|---|---|
| Képernyő / ablak / terület felvétel | WGC → Media Foundation MP4; terület vagy ablak kijelölése az overlay-en | – | M4 | ✅ |
| Mikrofon + rendszerhang | WASAPI loopback + mikrofon, órához igazított keverés, AAC | – | M4 | ✅ |
| Webkamera, PiP, alakváltás | Media Foundation; sarok, kör/téglalap, méret | Képernyő↔kamera váltás még nincs; élőben nem tesztelve | M4 | ◐ |
| Kurzorkiemelés, animált kattintások | A képkockába rajzolva | – | M4 | ✅ |
| Rajzolás felvétel közben | Szabadkézi vonal és nyíl a vezérlősávról | Alakzatok/lépésszám még nincs | M4 | ◐ |
| Hardveres kódolás | Media Foundation (NVENC/QSV/AMF az MFT-n keresztül), H.264 / HEVC | – | M4 | ✅ |
| Szünet / folytatás | A szünet kimarad a videóból | – | M4 | ✅ |
| Manuális és kattintásalapú auto-zoom | Zoom-kulcsok az előnézeten + automatikus zoom a kattintásnaplóból | – | M5 | ✅ |
| Background noise removal | Spektrális kapu (STFT, zajprofil a legcsendesebb részekből) | Nem AI | M5 | ✅ |
| Webkamera-háttér | Zöld háttér eltávolítása (chroma key) | ⚠ személy-szegmentálás AI nélkül nincs; élőben nem tesztelve | M5 | ◐ |
| Video trimming, Combine clips, Capture frames, GIF | Vágás, kettévágás, összefűzés, képkocka-export, GIF | – | M5 | ✅ |
| Video from images (narrált) | Képek + mikrofonos narráció → MP4 | – | M5 | ✅ |
| Open in Camtasia Editor | – | ⚠ termékspecifikus | M5 | ○ |
## 3. Képszerkesztő

Állapot 0.3.0 után.

| Snagit funkció | Phosframe megoldás | Eltérés | M | Állapot |
|---|---|---|---|---|
| Nem destruktív, objektumalapú szerkesztés | Objektumok külön a bitképtől; export a `phosframe-doc` renderelővel | Rétegek helyett rétegsorrend objektumonként | M2 | ✅ |
| Arrows, vonalak | Nyíl, vonal | – | M2 | ✅ |
| Shapes | Téglalap, ellipszis | Sokszög még nincs | M2 | ◐ |
| Text, Callouts | Szöveg (többsoros), szövegbuborék farokkal | – | M2 | ✅ |
| Step tool | Automatikus újraszámozás | – | M2 | ✅ |
| Stamps, ikonok | 10 beépített szimbólum-bélyegző | Saját képes bélyegtár: később | M2 | ◐ |
| Highlight, Magnify | Kiemelő, kör alakú 2× nagyító | Spotlight még nincs | M2 | ◐ |
| Blur, Pixelate | Elmosás, pixelesítés (valódi pixelművelet) | – | M2 | ✅ |
| Végleges kitakarás | Teljes pixelek tömör kitöltése; teszt igazolja | – | M2 | ✅ |
| Crop, resize, rotate, flip | Kivágó eszköz, Kép panel; visszavonható | – | M2 | ✅ |
| Borders, shadow, background, torn edge | Exportkori effektek, projektben tárolva | – | M2 | ✅ |
| Cut out (kivágás + összeillesztés) | – | – | M2 | ○ |
| Képek kombinálása | Kép beillesztése objektumként (fájl / vágólap) | – | M2 | ✅ |
| Színpipetta, színkorrekció | Pipetta (I); fényerő, kontraszt, telítettség, gamma | – | M2 | ✅ |
| Background remover | – | – | M3 | ○ |
| Edit cursor | A rögzített egérmutató külön képobjektum: mozgatható, átméretezhető, törölhető | – | M2 | ✅ |
| Undo/Redo, előzmények | Kattintható idővonal, a képműveleteket is tartalmazza | – | M2 | ✅ |
| Igazítás, csoportosítás, rétegsorrend | Többes kijelölés, csoportosítás, rétegsorrend, igazítás a vászonhoz | Egymáshoz igazítás még nincs | M2 | ✅ |
| Batch processing | – | – | M3 | ○ |
| Quick styles, themes, templates | Mentett gyorsstílusok (szín + vastagság) | Dokumentációs sablonok: M6 | M2 | ✅ |
| Átrendezhető panelek | `egui_dock` | – | M2 | ✅ |
| Export | PNG, JPEG, WebP, BMP, TIFF, GIF, AVIF, HEIC (WIC), PDF, vágólap | HEIC-hez Windows HEIF/HEVC bővítmény kell, különben AVIF | M2 | ✅ |
| Projektformátum | `.phosframe` (ZIP: manifest, eredeti PNG, objektumok, effektek) | – | M2 | ✅ |
## 4. Fejlett képfeldolgozás (AI nélkül)

Állapot 0.4.0 után.

| Snagit funkció | Phosframe megoldás | Eltérés | M | Állapot |
|---|---|---|---|---|
| Text recognition (grab, edit, delete text) | Windows.Media.Ocr; szöveg másolása; „szerkeszthetővé tétel”: háttérszínű kitöltés + szerkeszthető szöveg soronként | Betűtípus közelítő (Segoe UI) | M3 | ✅ |
| Smart Redact (**AI**) | OCR + szabályok (e-mail, telefon, IBAN, kártya, IP, URL, saját regex), egy kattintással vagy csoportosan | Szabályalapú, nem AI | M3 | ✅ |
| Automatikus és manuális kitakarás | Szabályok + kézi kitakaró eszköz | – | M3 | ✅ |
| Background remover | Szegélyről induló kitöltés tűréssel | Nem AI; egyszínű/átmenetes háttérre | M3 | ✅ |
| Smart move | Élkép-komponensek + egyszínű területek; kiemelés képobjektummá, lyukkitöltés a környezetből | Összetett (fotó/textúra) háttér kitöltése közelítő | M7 | ✅ |
| Simplify (SUI) | Egyszínű területek + objektumok dobozként, szövegsorok sávként, szerkeszthető csoportként | Ikonok nem jelennek meg | M7 | ✅ |
| Objektumfelismerés | UI Automation a rögzítéskor (M1) + képi felismerés bármely képen (élkép, egyszínű területek) | Nem AI | M7 | ✅ |
| Képek összeillesztése | Görgetős rögzítés (M1) + két kép illesztése a közös sávnál, bármely sorrendben | Csak azonos szélesség (függőleges) / magasság (vízszintes) | M7 | ✅ |
| Automatikus körbevágás | Egyszínű szegély levágása tűréssel | – | M7 | ✅ |
## 5. Dokumentáció (Step Capture)

| Snagit funkció | Phosframe megoldás | Eltérés | M | Proto |
|---|---|---|---|---|
| Step recorder | Alacsony szintű egérhook, kattintásonként képkocka + UIA-elemnév → lépésleírás-javaslat (HU/EN/DE) | – | M6 | ✅ |
| Szerkeszthető lépések, képek, leírások, átrendezés | Lépésrögzítő oldal; kép szerkesztése a képszerkesztőben és visszavétele | – | M6 | ✅ |
| Automatikus számozás, kattintott terület kiemelése | Gyűrű + sorszám a kattintás helyén (kikapcsolható) | – | M6 | ✅ |
| Edit cursor in Step Captures | A kattintásjelölő mutatja a helyet; a kép a szerkesztőben szabadon módosítható | Az egérkurzor nincs külön objektumként a lépésképen | M6 | ◐ |
| Templates, céges logó/színek | 3 beépített sablon (Klasszikus, Tömör, Arculatos) + cégnév, szín, logó | Saját sablon-szerkesztő nincs | M6 | ✅ |
| Export PDF, DOCX, HTML, Markdown | `krilla` (PDF), saját OOXML DOCX-író, önálló HTML, MD + képmappa | – | M6 | ✅ |
| Export PowerPoint (2026.1) | Saját OOXML PPTX-író, címdia + lépésenként dia | – | M6 | ✅ |

## 6. Könyvtár és fájlkezelés

| Snagit funkció | Phosframe megoldás | Eltérés | M | Állapot |
|---|---|---|---|---|
| Library, automatikus mentés | SQLite-katalógus, automatikus felvétel, mappa-indexelés | – | M3 | ✅ |
| Search, OCR-alapú tartalomkeresés | FTS5: cím, alkalmazás, címkék, OCR-szöveg | – | M3 | ✅ |
| Tags, kategóriák, gyűjtemények, kedvencek | Címkék, gyűjtemények, kedvencek | Snagit Collections felhős – nálunk helyi | M3 | ✅ |
| Szűrés alkalmazás, dátum, típus szerint | Szűrősáv | Weboldal (URL) szerinti szűrés még nincs | M3 | ◐ |
| Saját projektformátum | `.phosframe` | – | M2 | ✅ |
| Összeomlás utáni helyreállítás | 10 mp-enkénti mentés, indításkor ajánlat | – | M3 | ✅ |
| Batch processing | Kitakarás szabályokkal, export PNG-be | További receptek (átméretezés, effektek) később | M3 | ◐ |
| Drag-and-drop | Ki: könyvtárból és szerkesztőből (OLE); be: fájlok az ablakra | – | M3 | ✅ |
| Snagit-fájlok (.snagx) importja | ZIP-konténerből a legnagyobb kép | ⚠ valódi mintán nem tesztelve | M3 | ◐ |
## 7. Export és megosztás

| Snagit funkció | Phosframe megoldás | Eltérés | M | Proto |
|---|---|---|---|---|
| PNG, JPEG, BMP, TIFF, WebP, GIF | `image`, `webp` | – | M2 | ✅ (lásd 3. szakasz, Export) |
| HEIF | WIC HEIC / AVIF tartalék | ⚠ HEVC-bővítmény kell | M2 | ✅ |
| PDF | `krilla` | – | M2 | ✅ |
| MP4 | MF | – | M4 | ✅ |
| Snagx | `.phosframe` saját formátum; `.snagx` import | Saját formátum; a .snagx import valódi mintán nem tesztelve | M2/M3 | ◐ |
| Vágólap | CF_DIB + PNG formátum | – | M2 | ✅ (eredeti kép) |
| Drag-and-drop | OLE `IDataObject` a könyvtárból/szerkesztőből és a gyorspanelből | – | M3 | ✅ |
| Word, PowerPoint, Outlook | COM automatizálás: beszúrás a kurzorhoz / aktuális diára; új levél melléklettel | Csak asztali (klasszikus) Office esetén; az „új Outlook” nem automatizálható | M8 | ✅ (Word, PowerPoint élőben; Outlook nem) |
| Teams | Windows megosztás (Teams mint fogadó), vágólap | ⚠ közvetlen küldés nincs (nincs nyilvános helyi API) | M8 | ✅ |
| OneDrive, SharePoint, Google Drive, Dropbox | Felismert szinkronmappák (OneDrive, Dropbox, Google Drive, iCloud) + beállítható mentési mappák | ⚠ OAuth-os közvetlen feltöltés nincs: saját app-regisztráció kellene hozzá, és a döntés szerint a helyi/szinkronmappás mentés az alap | M8 | ✅ |
| Share Link, Screencast, Comments, Collections (**Felhő**) | Önálló HTML megosztási oldal + szinkronmappa / hálózati mappa; útmutatók HTML-exportja (M6) | ⚠ szándékos eltérés (offline, előfizetésmentes) | M8 | ✅ |
| Video captions, Chapter summaries (**AI, Felhő, Pro**) | Kézi feliratok (beégetve / SRT) és fejezetjelölők | ⚠ automatikus generálás nincs (tiltott AI) | M5 | ✅ |
| Camtasia Online / Send to Camtasia | – | ⚠ termékspecifikus, kimarad (jóváhagyás kell) | – | – |

## 8. Platform, UI, biztonság

| Követelmény | Phosframe megoldás | M | Proto |
|---|---|---|---|
| HU/EN/DE, futás közbeni váltás, rendszernyelv-felismerés | Fluent `.ftl` | M0 | ✅ |
| Sötét / világos téma | Saját palettapár | M0 | ✅ |
| Kikapcsolható animációk, CRT/scanline | Beállítások | M0 | ✅ |
| AS/400 pixelikonok (kapcsolható ikonstílus) | Beállítások | 1.9.4 | ✅ |
| DPI-skálázás, nagy felbontás | egui pont-alapú layout + felületi nagyítás | M0 | ✅ (125% teszt) |
| Aktív rögzítés vizuális jelzése | Piros keret + vezérlősáv videónál, lépésrögzítő sáv, tray-állapot | M1/M4/M6 | ✅ |
| Telemetria nélküli, offline működés | Nincs hálózati kód; küldés csak a felhasználó műveletére (Office, Windows megosztás, szinkronmappa) | M0/M8 | ✅ |
| Installer (saját, Phosframe-stílusú, HU/EN/DE) | `Phosframe_Setup.exe`: felhasználói/gépszintű, útvonal, Start menü, asztali ikon, társítások, autostart, nyomtató, OCR-csomag, frissítés visszagörgetéssel, eltávolítás adatmegtartással, csendes mód, kilépési kódok | M9 | ✅ (per-user élőben tesztelve; per-machine/UAC élőben nem) |
| Hordozható változat | ZIP + `portable.flag` → minden adat a `Data\` mappában | M9 | ✅ |
| Függőségek | Statikus C-futtatókörnyezet: nincs VC++ redist; minden más a Windows 11 része | M9 | ✅ |
| Kódaláírás | signtool SHA-256 + kötelező RFC 3161 időbélyeg (exe, setup, uninstall.exe); tanúsítvány a felhasználói tárolóból (`SIGN_THUMBPRINT`, nem exportálható kulcs) | M9 | ◐ (saját, önaláírt tanúsítvánnyal aláírva; más gépek nem fogadják el hitelesnek) |
| Reprodukálható build | `rust-toolchain.toml`, `--locked`, rögzített ZIP-időbélyegek, SHA256SUMS | M9 | ✅ |
| Licencek | `scripts/licenses.ps1` → `docs/licenses.md` + `THIRD-PARTY-LICENSES.txt`, engedélylista-ellenőrzéssel | M9 | ✅ |

## 9. Kiegészítő funkciók (1.2.0, kutatás: `08-hianyzo-funkciok.md`)

Mind kapcsolható a Beállítások → Funkciók részben (HU/EN/DE); az 1.2.0-ban a #7, #15 és #17 még nem volt az, ezt az 1.2.1 pótolta (audit K-5). A #1 kapcsolója az Explorer „Szerkesztés Phosframe-mel” menüpontját is ki-be kapcsolja (aktuális felhasználó), a #4 kapcsolója a „rögzítés utáni műveletek”.

| # | Funkció | Phosframe megoldás | Proto |
|---|---|---|---|
| 1 | Kép megnyitása fájlból / vágólapról | `Ctrl+V` a főablakban; Explorer „Szerkesztés Phosframe-mel” (SystemFileAssociations\image) | ✅ |
| 2 | Képernyőre tűzés | Keret nélküli, mindig felül lévő ablak; átlátszóság, nagyítás, átkattintható mód (Ctrl+Shift: újra fogható; 1.5.0) | ✅ |
| 3 | Gyorspanel rögzítés után | Lebegő bélyegkép: másolás, mentés, szerkesztés, tűzés, kihúzás (drag-out) | ✅ |
| 4 | Rögzítés utáni műveletek | Tűzés, OCR → vágólap, QR-olvasás; „utolsó terület” már korábban is | ✅ |
| 5 | Színpipetta | `Ctrl+Alt+C`, nagyító, vágólapra HEX, RGB vagy HSL formátumban (1.5.0), előzmények | ✅ |
| 6 | QR-olvasás | `rqrr`, offline | ✅ |
| 7 | Toll, radír, ívelt nyíl, betű/római számozás | Szerkesztő D, U, J; lépésszám stílusa | ✅ |
| 8 | Fájlnév- és mappasablonok | Helyőrzők, almappák, élő példa | ✅ |
| 9 | HDR-helyes képernyőkép | WGC Rgba16F + tónusleképezés (SDR fehérszint) | ✅ (HDR monitoron élőben) |
| 10 | Egykattintásos szépítés | 4 előbeállítás, lekerekítés, 16:9 / 1:1 | ✅ |
| 11 | Asztal elrejtése, értesítések | Asztali ikonok ki/be rögzítés és felvétel közben; értesítések: emlékeztető és gomb a „Ne zavarjanak” beállításhoz (1.5.0) | ◐ (a Windows programból nem engedi bekapcsolni a „Ne zavarjanak” módot; a nem dokumentált WNF-út kipróbálva, hatástalan) |
| 12 | Vonalzó | Szerkesztő Y: px, Δx/Δy, szög; rögzítési felületen M (1.5.0) | ✅ |
| 13 | Összeomlásbiztos videó | 30 s-os MP4-részek, stream copy összefűzés, helyreállítás | ✅ |
| 14 | Billentyűk a videóban | LL billentyűhook; csak gyorsbillentyűk és különleges billentyűk | ✅ |
| 15 | Szünet / folytatás / lépés elvetése felvétel közben | Gombok a lépéssávon (a szünet az M6 óta megvan) | ✅ |
| 16 | Lépés-zoom | Kivágás a kattintás körül | ✅ |
| 17 | Begépelt szöveg lépésként, jelszó nélkül | 1.1.0 | ✅ |
| 18 | Tipp / Figyelem / Megjegyzés | Blokk a lépés alatt, minden exportban | ✅ |
| 19 | Útmutatók → kézikönyv | Fejezetek, tartalomjegyzék (PDF-ben oldalszámmal), fejezet új oldalon | ✅ |
| 20 | Lépések GIF / MP4 | Animált GIF, MP4 3 s/lépés | ✅ |

## 10. Képnézegető (1.3.0, a felhasználó kérése)

Kapcsoló: Beállítások → Funkciók → Képnézegető (HU/EN/DE).

| Funkció | Phosframe megoldás | Proto |
|---|---|---|
| Alapértelmezett képnézegető | Bejegyzés (HKCU): ProgID, „Társítás”, Capabilities + RegisteredApplications; gomb a Gépház → Alapértelmezett alkalmazások oldalára | ✅ (bejegyzés/törlés teszttel; a Windows-beállítást a felhasználó végzi) |
| Lapozás a mappában | természetes sorrend, előre betöltött szomszédok, háttérszálas dekódolás; hibás/eltűnt fájlnál hibaüzenet, nem a régi kép (1.9.7) | ✅ |
| Nagyítás, illesztés, 100 %, mozgatás | görgő a mutató körül, húzás, dupla kattintás | ✅ |
| Teljes képernyő, diavetítés | F11/Enter/Esc, beállítható idő | ✅ |
| Forgatás, tükrözés | nézet; mentés a fájlba csak veszteségmentesen: JPEG-nél az EXIF-tájolás átírása, állóképes PNG-nél (EXIF nélkül) ugyanazok a pixelek a kiegészítő adatokkal; más formátumnál a szerkesztőből exportálás (1.3.3) | ✅ |
| Adatok, EXIF | `kamadak-exif` (BSD-2-Clause) | ✅ |
| Bélyegképsáv | háttérszálon, LRU (≤ 400) | ✅ |
| Törlés, átnevezés, másolás, áthelyezés | Lomtár (SHFileOperation, visszaállítható), F2, mappaválasztó | ✅ |
| Formátumok | `image` crate + WIC-tartalék (HEIC, AVIF, JXR, DDS, JXL, RAW a Windows-bővítményekkel) | ✅ (a WIC-ág ezen a gépen csak a telepített kodekekkel próbálható) |
| Animált GIF, EXIF-tájolás | képkockák időzítéssel; Orientation tag alkalmazva | ✅ |
| Csoportosított eszköztár, −/+ és %-nagyítás, lapozónyilak, mentetlen forgatás jelzése, saját állapotsor, `?` súgó (1.9.6) | keskeny ablakban „⋯” menü sortörés helyett; 100 % = 1:1 fizikai képpont | ✅ |

## 11. Kompakt sáv és tálca (1.6.0, kutatás: `kutatas/09-vekony-sav-talca.md`)

| # | Funkció | Phosframe megoldás | Proto |
|---|---|---|---|
| 1 | Kompakt sáv | Főablak ↔ vékony, mindig felül lévő sáv (címsor-gomb, Ctrl+Alt+B, dupla kattintás a fogantyún), vízszintes / függőleges | ✅ |
| 2 | Testreszabható gombok | 13 művelet, sorrend a Beállításokban, legfeljebb 10 a sávon, a többi a „…” menüben | ✅ |
| 3 | Felvételi állapot | Videó: idő, szünet, stop, mikrofon némítás + szintjelző; lépésrögzítés: lépésszám, szünet, lépés most, elvetés, befejezés | ✅ |
| 4 | Kimarad a rögzítésből | `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` | ✅ (élőben: affinity 0x11) |
| 5 | Mindig felül, hely, tapadás | Monitoronként mentett hely, 16 pt-on belül a szélhez tapad | ✅ |
| 7 | Tálcaikon | Piros/sárga pötty, idő a súgóban, bal/középső/dupla kattintás állítható, kitűzési tipp | ◐ (a kattintások élőben nem próbálhatók) |
| 6 | Halványítás nyugalomban | Átlátszó ablak, állítható átlátszatlanság, egér fölötte 100 %, felvétel közben mindig teljes (1.7.0) | ✅ |
| 11 | Elrejtés teljes képernyős programnál | `SHQueryUserNotificationState` (busy / D3D / prezentáció), másodpercenként; felvétel közben nem rejt el (1.7.0) | ✅ |
| 12 | Utolsó kép a sávon | Bélyegkép a sáv végén: kattintás → szerkesztő, húzás → OLE drag-out (1.7.0) | ✅ |
| 13 | Méret és stílus | Kicsi / közepes / nagy gombok, feliratok (1.7.0) | ✅ |
| 14 | Profilok | Képek / Videó / Dokumentálás + saját, váltás a sávon (1.7.0) | ✅ |
| 8 | Gombok a tálca-előnézet alatt + jump list | `ITaskbarList3::ThumbBarAddButtons` (max. 7, választható, saját ikonok szoftveres rajzolással), `ICustomDestinationList` feladatok `--action <id>`-vel (1.8.0) | ✅ (élőben: 5 gomb, 7 feladat, kattintás és --action) |
| 10 | Tálcagomb-állapot | `SetOverlayIcon` piros/sárga pötty felvételkor, `SetProgressValue` videóexportnál, foglalt jelzés útmutató-exportnál (1.8.0) | ◐ (a pötty élőben ellenőrizve, az export-haladás nem) |
| 9 | Appbar-dokkolás | most kimarad (döntés) | – |

## 12. UI/UX-audit (1.9.0, `UIUX-AUDIT-1.8.1.md`)

| # | Funkció | Phosframe megoldás | Proto |
|---|---|---|---|
| 1 | Fókusz és képernyőolvasó | `widgets::focus_ring` + `widget_info` a közös widgetekben, a kártyákon, a navigációban | ✅ (képernyőolvasóval nem próbálva) |
| 2 | Tartós hibapanel | Bezárásig kint marad, tördel, Másolás gomb | ✅ |
| 3 | Ablakméret / DPI | Min. 900×560, induló ≤ 90%, méret/hely/maximalizált mentése, elveszett monitor → középre | ✅ (1366×768 @125% képernyőképpel) |
| 4 | Fejlesztői elemek | Csak debug-buildben vagy `PHOSFRAME_DEV=1` | ✅ |
| 5 | Üres állapotok | `widgets::empty_state` (Könyvtár, Képnézegető, Videó) | ✅ |
| 6 | Típusskála | `theme::font::{label, num, small, body, title}` | ✅ |
| 7 | Szerkesztő eszköztár | Csoportok + „…” menü (kapcsolható), 4×2 színminta | ✅ |
| 8 | Lépésrögzítő export | „Exportálás ▾” menü (kapcsolható) | ✅ |
| 9–10 | Rögzítés / Beállítások rendezése | Rögzítési beállítások két csoporttal, monitorok a nyitott ablakoknál; útvonal középen rövidítve | ✅ |
| 11 | Kontraszt | `text3`, világos `accent_dim` ≥ 4,5:1, unit teszt | ✅ |
| 12–15 | Csiszolás | Kevesebb újrarajzolás, ismétlés megszüntetve, saját sáv-ikon, videó-címkék | ✅ |
| 16 | Kódba írt színek | A maradék fehér/fekete a képek színezése (textúra-tint), a téma nem változtathatja | – (tudatosan) |
