# Changelog

## [2.0.2] – 2026-12-09 – Átállás SlipTöffről, audit-javítások

- **Fájltársítás (F-1):** Andor döntése szerint csak a saját `.phosframe` és `.phosguide` típus van társítva. A régi `.sliptoff` és `.slipguide` fájlok a Megnyitás ablakból nyithatók meg, és a könyvtár is mutatja őket.
- **Frissítés SlipTöffről (F-2):** az első Phosframe-telepítés a SlipTöff-nél választott beállításokból indul: gépre vagy felhasználóra, asztali parancsikon, automatikus indítás, nyomtató, nyelv. A mappa a Phosframe alapmappája.
- **Fájlnévminta (F-3):** az átvett „SlipTöff_{date}_{time}” alapminta „Phosframe_{date}_{time}” lesz. A saját minta megmarad.
- **Szövegek (F-4):** „Szerkesztés Phosframe-mel”, „Phosframe-be”.
- **Dokumentáció (F-6, F-7):**
  - A testing.md parancsai és változói az új neveket használják.
  - A német mintaútmutató újragenerálva.
  - A kézikönyvek leírják, hogy a hordozható `Data` mappát kézzel kell átmásolni, és hogy mentés után a SlipTöff 1.9.8 nem nyitja meg a `.sliptoff` fájlt.
- **Hiba:** tétlen, nem mozgatott ablaknál elmaradt a 10 mp-es helyreállítási mentés és a virtuális nyomtató beérkező mappájának figyelése, mert az ablak nem frissült magától. Most időzítve felébred, a tétlen CPU-használat 0,5 % alatt marad.
- **Tesztelés (F-9):** a `screenshots.ps1` is hordozható másolatot futtat egy saját mappában, így sosem nyúl a valódi profilhoz.
## [2.0.1] – 2026-12-09 – Új ikon

- **Ikon:** pixeles lencse „>_” jellel, rögzítőkeretben (Andor terve). Program, telepítő, tálca és ablak ugyanazt használja, minden méretre (16–256 px) előre méretezve (`assets/phosframe-icon.rgba`, forrás: `assets/phosframe-icon-1024.png`).
- **Borítókép** a GitHubhoz és a README-hez: `assets/phosframe-cover.png` (1280×640).
## [2.0.0] – 2026-12-08 – Új név: Phosframe

A program új neve **Phosframe** (Andor döntése). A funkciók változatlanok.

- **Név mindenhol:** ablakcím, ASCII-logó („PHOSFRAME”), tálca, telepítő, Start menü, fájlnevek, szövegek HU/EN/DE.
- **Új fájltípusok:** projekt `.phosframe`, útmutató `.phosguide`. A régi `.sliptoff` és `.slipguide` fájlok továbbra is megnyílnak.
- **Adatok átvétele:** az első indításkor a program átmásolja a SlipTöff beállításait, könyvtárát és helyreállítási fájljait (`%APPDATA%\SlipToeff`, `%LOCALAPPDATA%\SlipToeff`); a régi mappák érintetlenek maradnak. A korábbi rögzítések a helyükön maradnak (a beállított mappák nem változnak).
- **Telepítő:** a sikeres telepítés után a régi SlipTöffet a saját eltávolítójával csendben eltávolítja, a felhasználó adatai megmaradnak. Gépszintű régi telepítésnél a Windows rendszergazdai engedélyt kér.
- **Új mappák új telepítésnél:** `Képek\Phosframe`, `Videók\Phosframe`, `Dokumentumok\Phosframe`.
## [1.9.8] – 2026-12-08 – Képnézegető: sérült kép, stabil tesztek

Az audit szál V-02 és T-01 csomagja (Andor: „mehet”).

- **V-02 – Sérült vagy nem megnyitható kép:** a képre ható parancsok (nagyítás, %-menü, Illesztés, 1:1, forgatás, tükrözés, teljes képernyő, Szerkesztés, Másolás, forgatás mentése) letiltva, az eszköztáron és a „⋯” menüben is; a fájlműveletek (törlés, átnevezés, áthelyezés) aktívak maradnak. A %-mező „– %”, az `E` billentyű nem vált a szerkesztőre.
- **V-02 – Diavetítés:** a Lomtárba törlés utáni diavetítés a következő képkockában indul (a smoke-viewer egyszeri hibájának oka).
- **T-01 – Tesztek:** a smoke-shell és a smoke-setup saját példánynevet használ, így nem ütközik egy közben futó audit-példánnyal.
## [1.9.7] – 2026-12-08 – Képnézegető: hibás vagy eltűnt fájl

Az audit szál U-101/U-102 javítása (`audit-patches/viewer-u101/U-101.patch`).

- **U-101:** ha a következő kép nem nyitható meg (eltűnt vagy sérült fájl), a vászon a „Betöltés…” vagy „A kép nem nyitható meg: …” szöveget mutatja; az előző kép nem marad ott az új fájlnév alatt, így a Másolás, a forgatás mentése és a Szerkesztés sem hat a rossz képre.
- **U-102:** a sikertelen betöltést a program nem ismétli minden képkockánál; lapozással vagy új megnyitással újra lehet próbálni.
## [1.9.6] – 2026-12-08 – Átdolgozott képnézegető

Az audit szál V-01 csomagja (`audit-patches/viewer-v01/V-01.patch`, a tervet Andor jóváhagyta: „mehet”).

- **Eszköztár csoportokban:** Megnyitás · lapozás · nagyítás · forgatás · diavetítés és teljes képernyő; jobbra a feliratos „Szerkesztés” fő gomb, Másolás, külön a Törlés, „⋯”, és a feliratos „Adatok” / „Bélyegképek” kapcsolók.
- **Keskeny ablakban** nincs sortörés: ami nem fér ki, a „⋯” menübe kerül; a lapozás mindig látszik.
- **Nagyítás:** −/+ gombok, %-menü (Illesztés, 50, 100, 200, 400 %), jelvény a kép sarkában; 125 %-os Windows-skálán a 100 % most valóban 1:1 fizikai képpont.
- **Lapozónyilak** a kép két szélén, ha az egér a képen van.
- **Mentetlen forgatás jelzése:** sáv a kép tetején „Mentés a fájlba” és „Visszaállítás” gombbal.
- **Adatok panel** rendezve (rövidített mappa, „Megjelenítés a mappában”), a bélyegképsáv középre igazítva, a képernyőolvasó a fájlnevet és a kijelölést is megkapja; egyetlen képnél a Bélyegképek kapcsoló letiltott.
- **Saját állapotsor** a nézegetőben (pozíció, nagyítás, fő billentyűk), és `?` / `F1` billentyűparancs-súgó.
- **5 új ikon** mindkét készletben (nagyítás be/ki, 1:1, balra forgatás, bélyegképsáv); 23 új szöveg HU/EN/DE.
- A billentyűparancsok nem változtak.
## [1.9.5] – 2026-12-08 – A master audit javításai

A Codex master auditjának 11 javítócsomagja (`audit-patches/master-audit-1.9.4/F-01…F-11`, Andor jóváhagyásával: „mind”). Ez a csomag helyettesíti az `audit-1.9.4.patch`-et.

- **F-01 – Ikonok:** az AS/400 pixelikonok a kis (22–26 pontos) gombokon is látszanak (élsimítás nélkül rajzolva); a maradék karakteres gombok (gyorsstílus „+”, Könyvtár kedvencjelző) rajzolt ikont kaptak.
- **F-02 – Kijelölés:** rétegsorrend-váltás után minden kijelölt objektum kijelölve marad, nem a szomszédja (új teszt).
- **F-03 – Sáv, kitűzött kép, menük:** a kitűzött kép a képernyő szélén is a munkaterületen belül marad; a menük a monitor munkaterületén belül, a helyes DPI-vel nyílnak, nem villannak fehéren, Esc-re bezárulnak, és kimaradnak a felvételből.
- **F-04 – Tálca:** a piros felvételjelző újrapróbálkozik, ha a Windows elsőre elutasította; a félig elkészült ikonok is felszabadulnak.
- **F-05 – smoke-shell:** a teszt a valódi eseményekre vár fix idő helyett, és a kapcsoló gombra csak egyszer kattint.
- **F-06 – Kikapcsolt funkciók:** a „…” menü, a gyorsbillentyűk és a tálcagombok nem kínálnak kikapcsolt funkciót; a sávsorrend nyilai csak érvényes cserét engednek.
- **F-07 – Kontraszt és nevek:** a keresőmező kerete és helyőrzője legalább 4,5:1 kontrasztú; a Design oldal ikonjainak neve HU/EN/DE.
- **F-08 – Csökkentett mozgás:** kikapcsolt animációk mellett a felvételjelző pont folyamatosan látszik.
- **F-09 – Teszthookok és segédfolyamatok:** a program és a telepítő ugyanúgy szűri a teszt-környezetváltozókat; a vágólap-tesztek saját adattal dolgoznak.
- **F-10 – Küldés:** minden küldés saját ideiglenes fájlt kap, a törlés megvárja a fogadó programot.
- **F-11 – Videószerkesztő kis ablakban:** 900×560-on is látszik a teljes idővonal és az MP4-export gomb.

## [1.9.4] – 2026-12-06 – Menük egészben, rendezett ikonok

Andor két hibajelzése alapján (a kompakt sáv „További műveletek” menüje levágódott; az Objektumok fül ikonjai szét voltak csúszva), és az összes hasonló hely átnézése.

### Menük, amelyek nem vágódnak le
- A kompakt sáv „…” és profil menüje saját kis ablakban nyílik a sáv alatt (hely híján fölötte), függőleges sávnál mellette; mindig a képernyőn belül marad. Esc vagy bárhová kattintás bezárja.
- A kitűzött kép jobbklikk menüje is saját ablakban nyílik a mutatónál, így kis képnél sem vágódik le (új cím: „Kitűzött kép”).
- Mindkét menüablak kimarad a képernyőképekből és felvételekből.
- Javítva: a függőleges kompakt sáv ablaka minden képkockán 2 ponttal szélesebb lett, ezért üres, széles fekete sávvá nőtt. Most pontosan a gombok szélessége.

### Rajzolt ikonok a betűjelek helyett
- Objektumok fül: előre/hátra rendezés, csoportosítás és a hat igazítás saját rajzolt ikont kapott (eddig Unicode-jelek voltak, amelyek a betűtípustól függően elcsúsztak); két sorban: rendezés és csoport, alatta az igazítás. A már legfelül/legalul lévő objektumnál a hatástalan gomb letiltott.
- Videószerkesztő: 1 mp / 1 képkocka léptetés, kezdő- és végpont, bezárás ikonnal és névvel.
- Videó oldal: szerkesztés (toll) és „Megjelenítés a mappában” (mappa) ikon.
- Beállítások → kompakt sáv sorrendje: fel/le ikon névvel; Könyvtár: „Gyűjtemény létrehozása” (+) és „Csak kedvencek” (csillag) ikon.
- A gyorspanel bezárás gombjának neve „Bezárás” (eddig „✕”).

### AS/400 pixelikonok
- Beállítások → Megjelenés → „AS/400 pixelikonok”: minden ikon 12 × 12-es, zöld terminál-stílusú pixelgrafikaként jelenik meg (alapból ki). A készletet a Codex rajzolta, kézzel átnézve.

## [1.9.3] – 2026-12-06 – Egységes megjelenés, semmi sem lóg ki

A Codex UI/UX-audit javítócsomagja (`audit-patches/audit-1.9.2-codex-uiux.patch`, Andor jóváhagyásával), az audit „következő kiadás” pontjai, és egy teljes átnézés kis, közepes és teljes méretű ablakban, magyarul, angolul és németül.

### Az audit csomagjából
- Kis ablakban a Videó oldal és az üres Lépésrögzítő görgethető, minden vezérlő elérhető.
- A gombok felirata az ikonnal azonos színű; a zöld gombon sötét, a letiltotton halvány.
- A „Neonfény” kapcsoló minden gomb és panel derengésére hat.
- Világos téma: az elsődleges gomb és a figyelmeztető szöveg is legalább 4,5:1 kontrasztú (új teszt).
- Az üres Képnézegető nem mutat aktívnak letiltott eszközt; a lépések sorrendje fel/le nyilat kap.
- Lefordított feliratok: „Lépésrögzítő” súgópanel, „Helyreállítás”, „1 képkocka”, „Átnevezés”; a magyar Beállításokban „Neonfény” és „CRT-effekt (pásztázó sorok)”.

### Kép és videó CRT-csíkok nélkül
- A szerkesztő vászna, a Lépésrögzítő képei és a videószerkesztő előnézete mindig csíkozás nélkül látszik, ahogy a Képnézegető is.

### Semmi sem lóg ki
- A panelek sosem nőnek túl a helyükön (Videó, Lépésrögzítő lépés-panelje).
- A Lépésrögzítő Dokumentum panelje: a címkék egy 294 pontos oszlopban tördelnek, az értékek a Beállításokkal egy vonalban kezdődnek.
- A „Ne zavarjanak” gomb keskeny ablakban új sorba kerül.
- A szerkesztő jobb oldali panelje legalább akkora, hogy a három fül kiférjen.
- A szerkesztő tulajdonságpaneljén a csúszkák a panelhez igazodnak.
- A sima gombok ugyanolyan magasak, mint a SlipTöff saját gombjai; a Képnézegető „…” gombja ugyanolyan ikongomb, mint a szerkesztőé.
- A Könyvtár keresőmezője keskeny ablakban kisebb, így a szűrők egy sorban maradnak.
- A videószerkesztő előnézete teljes méretű ablakban középen van.

### Következetesség
- Törlés mindenhol kuka ikonnal és névvel (videószerkesztő: klip, nagyítás, fejezet, felirat, narráció; Rögzítés: profil); a „×” csak bezárást jelent.
- Az üres szerkesztő a közös üres-állapot elrendezést használja („Kijelölt terület” és „Megnyitás…”).
- A Videó oldal beállításai kapcsolók, mint a Beállításokban.
- A gyorsstílus-minták és a kompakt sáv mikrofongombja nevet és fókuszgyűrűt kapott.
- A videó idővonalán a feliratsáv palettaszínt használ.

## [1.9.2] – 2026-12-06 – Útvonalak és képernyőolvasó-nevek

Az 1.9.1 ellenőrzésének észrevétele és a STATUS-ban jelzett hiány.

- **Útvonalak a Beállításokban:** a mentési mappák és a beállítások helye csak egyszer, középen rövidül, pontosan a rendelkezésre álló helyhez mérve. A mappa neve a végén mindig látszik, a teljes útvonal súgóban.
- **Képernyőolvasó-nevek a többi oldalon is:**
  - Rögzítés: fix méret szélessége és magassága, sorozat időköze és darabszáma, profil neve, késleltetése és billentyűje;
  - Könyvtár: keresés, típus- és alkalmazásszűrő, új gyűjtemény, címkék;
  - Lépésrögzítő: lépés szövege, a lépés alatti blokk és szövege, cím, bevezető, fejezetcímek, cégnév;
  - Videó: visszaszámlálás, kamera, kamerakép mérete, képenkénti idő, és a videószerkesztő mezői (vágások kezdete és vége, zajszűrés, nagyítások, fejezetek, feliratok, GIF beállítások);
  - Képnézegető: átnevezés; kitűzött kép: átlátszóság.
  - Az új nevek magyarul, angolul és németül is megvannak.

## [1.9.1] – 2026-12-06 – Az 1.9.0 ellenőrzésének észrevételei

Az `AUDIT-1.9.0-uiux.md` öt új pontja és a két részben kész pont.

- **Tab-sorrend:** a címsor húzófelülete és ablakgombjai (kis méret, kompakt sáv, teljes méret, bezárás, nyelvválasztó) nincsenek a Tab-sorrendben, egérrel ugyanúgy működnek. Az első Tab a navigáció első pontjára ugrik, így Tab, Tab, Enter már nem zárja be az ablakot.
- **Kevesebb újrarajzolás:** a címsor kurzora csak akkor villog, ha az ablak fókuszban van és 10 másodpercen belül volt bevitel. Újrarajzolást csak a következő váltásra kér, a 250 ms-os ütem helyett.
- **Képernyőolvasó-nevek:** a Beállítások legördülő listái, csúszkái és szövegmezői (nyelv, CRT erősség, felületméretezés, profil, tálca-kattintások, sablonok, diavetítés ideje, gyorsbillentyű-gomb) és a szerkesztő vezérlői (vonalvastagság, ív, szöveg, tépett szél, margó, képkorrekciók, háttér-tűrés, OCR-szöveg) a mellettük álló feliratot kapják névként.
- **Eltűnt monitor:** a mentett ablakméret megmarad (a képernyőhöz igazítva), csak a hely kerül középre.
- **Kompakt sáv ikonja:** keskeny, lekerekített sáv három ponttal, ablakkeret nélkül, hogy ne hasonlítson a „visszaállítás” ikonra.
- **Betűméretek a szerkesztőben:** a maradék `mono(11/12)` a közös típusskálát használja, a panelcímke 10,5-ös.
- **Beállítások:** a „Mentési mappák” panel ugyanolyan széles, mint a többi (a gombok jobbra, az útvonal a maradék helyen rövidül).
- **Sorvégek:** minden forrásfájl LF; `.gitattributes`, `.editorconfig` és `rustfmt.toml` (`newline_style = "Unix"`) tartja így.

## [1.9.0] – 2026-12-06 – UI/UX-audit javításai

Az `UIUX-AUDIT-1.8.1.md` mindhárom lépése, Andor jóváhagyásával és az ajánlott válaszokkal. Az új kapcsolók a Beállítások → Funkciók részben vannak, magyarul, angolul és németül is.

### Alapok
- **Billentyűzet és képernyőolvasó:**
  - a saját gombok, ikongombok, kapcsolók, rögzítési kártyák, a navigáció, a nyelvválasztó és a színminták fókuszgyűrűt rajzolnak (Tab, Enter/Szóköz);
  - ezek a vezérlők nevet is adnak a képernyőolvasónak (az ikongombok a súgószövegüket);
  - a kapcsolók a mellettük álló felirattal együtt nevet kapnak, a felirat kattintásra a kapcsolót is váltja.
- **Hibák:** a hibaüzenet kint marad, amíg be nem zárod (×), több sorba törik, és van „Másolás” gombja. Ha rögzítés közben, rejtett ablaknál keletkezik, a megjelenéskor is ott van.
- **Ablakméret:**
  - a főablak legkisebb mérete 900×560 pont, így elfér egy 1366×768-as kijelzőn 125%-on is;
  - az induló méret a képernyő legfeljebb 90%-a;
  - a méretet, a helyet és a teljes méretű állapotot a SlipTöff megjegyzi. Ha az a monitor már nincs meg, középre kerül.
  - Keskeny ablakban a szerkesztő mentés- és küldésgombjai második sorba kerülnek.
- **Fejlesztői elemek:** a „Fejlesztői verzió” címke, a „Design system” oldal és az állapotsor „UI x ms” mérése csak fejlesztői buildben látszik (vagy `SLIPTOFF_DEV=1` mellett).

### Rend
- **Üres állapotok:** a Könyvtár, a Képnézegető és a Videó „Legutóbbi felvételek” listája ikont, egy mondatot és egy következő lépést mutat („Új rögzítés”, „Kép megnyitása…”). Ha szűrés miatt üres a lista, ezt írja ki.
- **Betűméretek:** egységes típusskála (`theme::font`). A választógombok (pl. késleltetés, szabad/fix) sans betűsek, mono csak számokra, címkékre és útvonalakra kerül.
- **Szerkesztő eszköztár:** az eszközök csoportokban vannak (kijelölés, rajz, szöveg, effekt), elválasztóval. A ritkán használtak egy „…” menübe kerültek, kikapcsolható: *Ritkán használt eszközök a „…” menüben*. A színminták fix 4×2-es rácsban vannak.
- **Lépésrögzítő:** egyetlen „Exportálás ▾” menü a formátumokkal a 8 külön gomb helyett, kikapcsolható: *Egy „Exportálás ▾” menü*. A Mentés és a Mentés másként egyforma gomb.
- **Rögzítés oldal:**
  - a „Késleltetés” panel neve „Rögzítési beállítások” lett, két csoporttal (Időzítés, Terület és görgetés);
  - a monitorlista a „Nyitott ablakok” mellé került.
- **Beállítások:** a hosszú útvonalak középen rövidülnek, és teljes súgószöveget kapnak. A „nincs telepítve” jelzés olvashatóbb, a „Megnyitás” ugyanolyan gomb, mint a „Tallózás…”.
- **Kontraszt:** a halvány szövegszín (`text3`) és a világos téma `accent_dim` színe mindenhol legalább 4,5:1. Ezt egy unit teszt ellenőrzi.

### Csiszolás
- A rövid megerősítő üzenet nem rajzol minden képkockát, csak az eltűnésekor.
- Az „Offline · nincs telemetria” felirat csak az állapotsorban maradt, az oldalsávban nem ismétlődik.
- A kompakt sáv címsorgombja saját ikont kapott.
- Videó képekből: „Képenként:” címke, és a „Narráció felvétele” gomb csak kiválasztott képekkel aktív.

## [1.8.1] – 2026-12-05 – Auditjavítások

A független audit javítócsomagja (`audit-patches/audit-1.8.0.patch`, részletek: `AUDIT-1.8.0-codex2.md`). Andor jóváhagyásával került be. A korábbi audit-patch-ek helyére lép.

### Javítva
- **Tálca (1.8.0):**
  - debug-buildben nem áll le az első tálcaikon rajzolásakor;
  - nincs GDI-handle-szivárgás, ha a tálcagombok nem adhatók hozzá (tálcára rejtett ablak);
  - a Beállításokban átállított gombkészlet után a kattintás azt a műveletet futtatja, amelynek az ikonja látszik.
- **Kompakt sáv (1.7.0):** a kihúzott kép fájlneve nem jöhet projektfájlból, az áttetszőség nem lehet `nan`.
- **A második Codex-review 24 megállapítása**, köztük:
  - **videó:** az ismételt helyreállítás nem írja felül a kész videót, a részek sávonként ellenőrzöttek, a lezárási hiba nem vész el; kilépéskor a futó felvétel rendben lezárul;
  - **telepítő és eltávolító:** nem lép ki junctionön át a programmappából, megtartja a felhasználó saját `docs`-fájljait, és a megszakadt frissítés nem hagy félkész telepítést;
  - **export:** a GIF-, kép- és HEIC-export ideiglenes fájlba ír, és csak sikeres lezárás után cseréli le a meglévő fájlt;
  - **könyvtár:** a törlés és az OCR-írás az azonosító mellett az útvonalat is ellenőrzi, és helyesen kezeli a junction mögötti elemeket;
  - **egyéb:** a webkamera keskeny régión, a projektfájl effektusai, a mikrofon-időtúllépés, a nem Unicode-os argumentumok, a nagy `.ftl` fájlok és a BSTR-szivárgás is javítva.

## [1.8.0] – 2026-12-05 – Tálca: gombok az előnézet alatt, jump list, gombállapot

A `kutatas/09-vekony-sav-talca.md` 8. és 10. tétele. Mind kapcsolható a Beállítások → Funkciók → Kompakt sáv → Windows-tálca részben, magyarul, angolul és németül.

### Hozzáadva
- **Gombok a tálca-előnézet alatt** (#8): ha az egér a SlipTöff tálcagombja fölött áll, az előnézet alatt legfeljebb 7 rögzítőgomb jelenik meg (alapból terület, teljes képernyő, ablak, videó, lépésrögzítés). A gombok kiválaszthatók, az ikonok a program saját vektoros ikonjai. Rejtett főablaknál is működnek.
- **Jump list** (#8): a tálcagomb jobb klikk menüjében hét feladat: terület, teljes képernyő, ablak, videó, lépésrögzítés, színpipetta, nézegető. Ha a SlipTöff nem fut, elindul és végrehajtja (`sliptoff.exe --action <művelet>`).
- **Tálcagomb-állapot** (#10): felvétel közben piros (videó) vagy sárga (lépésrögzítés) pötty a tálcagombon, videóexportnál valós haladásjelző, útmutató-exportnál „foglalt” jelzés.

## [1.7.0] – 2026-12-05 – Kompakt sáv: profilok, megjelenés, utolsó kép

A `kutatas/09-vekony-sav-talca.md` 6., 11., 12., 13. és 14. tétele. Mind kapcsolható a Beállítások → Funkciók → Kompakt sáv részben, magyarul, angolul és németül.

### Hozzáadva
- **Profilok** (#14):
  - beépített profilok: Képek, Videó, Dokumentálás;
  - saját profil létrehozható, átnevezhető és törölhető;
  - a sáv bal szélén lévő betűre kattintva lehet profilt váltani, a gomblista mindig az aktív profilt szerkeszti;
  - az 1.6-os gombválasztás az első profil lesz.
- **Megjelenés** (#13):
  - gombméret: kicsi, közepes vagy nagy;
  - az ikonok mellett felirat is kérhető.
- **Halványítás** (#6): ha nincs fölötte az egér, a sáv halványabb, az átlátszatlanság állítható (20–100 %). Felvétel közben mindig teljes.
- **Elrejtés teljes képernyős programnál** (#11): amíg játék, vetítés vagy teljes képernyős videó van elöl, a sáv eltűnik. Felvétel közben nem tűnik el.
- **Utolsó rögzítés a sávon** (#12): a sáv végén az utolsó rögzítés bélyegképe látszik. Kattintásra megnyílik a szerkesztőben, húzással bármilyen programba átvihető.

## [1.6.0] – 2026-12-05 – Kompakt sáv

Ez a `kutatas/09-vekony-sav-talca.md` első kiadása (1., 2., 3., 4., 5. és 7. tétel). Kapcsoló: Beállítások → Funkciók → Kompakt sáv. Minden szöveg magyarul, angolul és németül is elérhető.

### Hozzáadva
- **Kompakt sáv:** a főablak egy vékony, mindig felül lévő sávvá csukható. Bekapcsolni a címsor új gombjával vagy a Ctrl+Alt+B gyorsbillentyűvel lehet. Visszanyitni a ⤢ gombbal, a fogantyúra dupla kattintással vagy ugyanazzal a gyorsbillentyűvel lehet. A sáv vízszintes vagy függőleges lehet.
- **Testreszabható gombok:** a Beállításokban választható, mely műveletek kerüljenek a sávra és milyen sorrendben. 13 művelet közül lehet választani, köztük a terület, a teljes képernyő, az ablak, az utolsó terület, a menü, a görgetés, a videó, a lépésrögzítés, a színpipetta, a vágólap, a szerkesztő, a könyvtár és a nézegető. A sávon legfeljebb 10 gomb fér el, a többi a „…” menübe kerül.
- **Felvételi állapot a sávon:**
  - videó közben a sáv felvételjelzőt, időt, szünet- és stop gombot mutat, a mikrofon szintjelzővel együtt látszik, és rákattintva némítható;
  - lépésrögzítés közben a lépésszámot, a szünet, a „lépés most”, az utolsó lépés elvetése és a befejezés gombot mutatja, a „GÉPELÉS” jelzéssel együtt.
- **Nem kerül rá a rögzítésekre:** a sáv soha nem jelenik meg a képernyőképeken és a felvételeken (`WDA_EXCLUDEFROMCAPTURE`, élőben ellenőrizve).
- **Elhelyezés:** a sáv a fogantyújánál húzható, a képernyő széléhez tapad, és monitoronként megjegyzi a helyét. Ha az a monitor már nincs meg, az elsődleges monitor tetejére kerül.
- **Tálcaikon:**
  - felvétel közben piros, szünetben sárga pötty jelzi az állapotot, az időt az ikon súgója mutatja;
  - a bal, a középső és a dupla kattintás művelete állítható (főablak, kompakt sáv, terület, teljes képernyő, színpipetta, semmi);
  - a Beállításokban tipp mutatja, hogyan hozható ki az ikon a Windows 11 rejtett (^) területéről.

### Változott
- A lebegő gyorsrögzítő panel helyét a kompakt sáv vette át, ha a funkció be van kapcsolva. Kikapcsolt kompakt sávnál marad a régi panel. A tálcamenü „Lebegő panel” pontja a kompakt sávot kapcsolja.

## [1.5.0] – 2026-12-05 – A kiegészítő funkciók hiányzó részei (audit 1.4.0)

### Hozzáadva
Mind kapcsolható a Beállítások → Funkciók részben, magyarul, angolul és németül.
- **Átkattintható tűzött kép** (#2): a tűzött kép jobb klikk menüjében bekapcsolható, ilyenkor a kattintás az alatta lévő ablakhoz jut, a keret narancssárga lesz. A Ctrl+Shift nyomva tartásával újra megfogható.
- **Színpipetta HSL-ben** (#5): a vágólapra HEX, RGB vagy HSL formátumban másol. Az előzmények súgója mindhármat mutatja.
- **Vonalzó a rögzítési felületen** (#12): terület kijelölése közben az M billentyűvel pixelpontos távolságot, Δx/Δy értéket és szöget mérhetsz a kimerevített képernyőn.
- **Értesítés-emlékeztető** (#11): ha a Windows épp megjeleníti az értesítéseket, a Videó és a Lépésrögzítő oldal figyelmeztet, és egy gombbal megnyitja a „Ne zavarjanak” beállítást. A Windows nem kínál programoknak támogatott módot a „Ne zavarjanak” bekapcsolására. A nem dokumentált WNF-utat kipróbáltam, de a Windows értesítési állapota nem változott tőle, ezért nem került be.
- A lépésrögzítő szüneteltetése és folytatása (#15) az M6 óta a felvételi sávon van. A funkciómátrix sora most ezt is leírja.

### Javítva
- **Indítás közvetlenül a kilépés után:** ha a program egy példánya épp kilépett, és közben elindult egy új, az új indítás eddig elveszhetett. Most az új példány átveszi a szerepet: 0–150 ms-os késleltetéssel 5/5 próbában elindult.
- **Füsttesztek** (S1, audit javításcsomag): valódi portable SlipTöff mellett nem törlik a felhasználó `Data` mappáját és a `portable.flag` fájlt.

## [1.4.0] – 2026-12-05 – Belső szerkezet (audit 1.3.5)

### Javítva
- **Eltávolító és frissítés** (J1): a mappabejárás nem követi a csomópontokat (junction) és a hivatkozásokat. Így egy `docs\` alatti csomópont sem vezetheti a régi telepítések eltávolítását vagy a felhasználói fájlok megtartását egy másik mappába. Ez az audit javításcsomagja, átnézve és tesztelve.
- Az 1.3.5-ös leírás pontosítása: a tálcán futó példány lefoglalt (privát) memóriája az audit mérése szerint 143–148 MB. A Feladatkezelő „Memória” oszlopában (munkakészlet) valóban kb. 7 MB.

### Változott
- **Kódszerkezet:** az `App` struktúra 98 mezőjéből 51 maradt, a többi 47 öt csoportba került:
  - videó (`VideoState`);
  - megosztás és nyomtató (`ShareState`);
  - könyvtár (`LibraryState`);
  - rögzítési beállítások és sorozatok (`CaptureState`);
  - tesztkampók (`ScriptState`).

  A program működése nem változott, ezt minden teszt és smoke teszt ellenőrzi.

## [1.3.5] – 2026-12-05 – Audit-javítások (1.3.4), tálcás memória, kódszerkezet

### Javítva (audit 1.3.4)
- **Szürke PNG** (F1): az 1, 2 és 4 bites szürke PNG átlátszósági kulcsa forgatás után is érvényes, kétbájtos marad. Eddig egybájtos lett, és a fájl hibás volt.
- **Word- és PowerPoint-export** (F2): az útmutató szövegében lévő vezérlőkarakterek (például a Wordből másolt függőleges tabulátor) már nem teszik érvénytelenné a DOCX- és PPTX-fájlt. A függőleges tabulátorból sortörés lesz, a többi vezérlőkarakterből szóköz.
- **PDF-export** (F3): ritka hibánál sem omlik össze a program.
- **Útmutató mentése** (F4): ha a mentés nem sikerül, nem marad ott `.slipguide.tmp` fájl.
- **Régi telepítések eltávolítása** (F5): az 1.2.1 előtti telepítéseknél az eltávolító már nem törli az egész mappát. Csak a mindig telepített fájlokat törli (program, eltávolító, licencek, `i18n`, `docs`), a felhasználó saját fájljai maradnak.
- STATUS.md: tabulátor helyett helyes útvonal (F6).

### Változott
- **Tálca:** ha a program néhány másodpercig csak a tálcán fut (és nem rögzít), elengedi a könnyen újratölthető gyorsítótárakat (könyvtár- és nézegető-bélyegképek, betöltött képek), és a használaton kívüli memórialapokat visszaadja a Windowsnak. A Feladatkezelő „Memória” oszlopában ez kb. 100 MB helyett 7 MB-ot jelent. A lefoglalt (privát) memória kb. 119 MB marad, ezt az OpenGL-meghajtó foglalja.
- **Kódszerkezet:** az alkalmazás fő fájlja 5435 sorról kb. 1600 sorra csökkent; az oldalak és a rögzítési folyamat külön modulokba kerültek. Hozzájött négy unit teszt a tiszta logikára: hová nyílik egy fájl, a megnyitási kérések formátuma, a szövegrövidítés, és hogy minden oldalnak és profilnak van-e szövege mindhárom nyelven.

## [1.3.4] – 2026-12-05 – Palettás PNG forgatása

### Javítva
- A palettás PNG-k és az 1, 2 vagy 4 bites szürke PNG-k forgatás és tükrözés mentése után is megtartják a színtípusukat, a bitmélységüket, a palettájukat és az átlátszóságukat. Eddig 8 bites RGB-ként mentődtek: a pixelek azonosak voltak, de a fájl nagyobb lett (audit 1.3.3, A1). A színprofil, a háttérszín, az sBIT és a hisztogram adat is megmarad.
- Funkciómátrix: a forgatás mentésének leírása a mostani, veszteségmentes működést írja le (A2).

## [1.3.3] – 2026-12-05 – Képnézegető: szigorú lista a forgatás mentéséhez (audit 1.3.2)

### Javítva
- **Forgatás és tükrözés mentése:** pontosan két esetben ír fájlt, ahol semmi nem veszhet el:
  - **JPEG:** csak az EXIF-tájolás változik;
  - **állóképes PNG EXIF nélkül:** ugyanazok a pixelek, a szöveges, felbontás- és színadatokkal együtt.

  Minden mást elutasít, és a szerkesztőt javasolja:
  - animált PNG (eddig csak az első képkocka maradt meg) és EXIF-es PNG (a tájolás nem illett volna a forgatott pixelekhez);
  - PBM, PGM és PPM (eddig PAM formátumba íródott, a kiterjesztés megtartásával);
  - QOI és TGA.
- A dokumentáció és a kódmegjegyzés már nem állítja, hogy a TIFF, a BMP, az ICO és a TGA menthető.

## [1.3.2] – 2026-12-05 – Képnézegető: mentés minden adattal (audit 1.3.1)

### Javítva
- **Forgatás és tükrözés mentése** (N2):
  - Csak olyan fájlt ír felül, amelynek minden adatát vissza tudja írni.
  - PNG: a szöveges adatok (tEXt, zTXt, iTXt), a felbontás (pHYs, negyed fordulatnál x és y felcserélve), a gamma és a színadatok, az idő és az eXIf is megmarad.
  - QOI, PNM és TGA továbbra is menthető.
  - A több oldalas TIFF, a több méretű ICO, a BMP (felbontás) és a GIF (paletta) mentését elutasítja, és a szerkesztőt javasolja.
- A törlés párbeszédablaka csak egyszer kérdezi le, van-e Lomtár a meghajtón (eddig minden képkockánál).
- A képnézegető-társítás törlése (alkalmazás és eltávolító) pontosan ennek a programnak az útvonalát nézi. Így a `…\SlipTöff2` mappában lévő másolatot már nem tekinti a `…\SlipTöff` mappában lévőnek.

## [1.3.1] – 2026-12-05 – Képnézegető-javítások (audit 1.3.0)

### Javítva
- **Törlés** (N1): ahol nincs Lomtár (hálózati, `subst`- és sok USB-meghajtó), a nézegető nem töröl csendben véglegesen, hanem külön megkérdezi: „Végleges törlés?”. Enterrel ez nem hagyható jóvá. Ha a Windows mégis véglegesen törölne (a Lomtárnál nagyobb fájl), figyelmeztet.
- **Forgatás és tükrözés mentése** (N2):
  - minőségvesztés nélkül történik;
  - JPEG-nél csak az EXIF-tájolás változik, így a kép, az EXIF, a GPS és a színprofil érintetlen marad;
  - PNG, TIFF, BMP és a többi veszteségmentes formátum azonos bitmélységgel íródik, a PNG a színprofilt is megtartja;
  - az írás ideiglenes fájlba, majd cserével történik;
  - animációt, WebP-t és a Windows-kodekes formátumokat nem menti, hanem a szerkesztőt javasolja.
- **Bélyegképek** (N4): a Windows kicsinyítve dekódolja őket (JPEG), tájolással; GIF-ből csak az első képkockát veszi.
- **A társítás törlése** (N5): az üresen maradt kulcsokat is törli. A közös `Applications\SlipTöff.exe` bejegyzést csak akkor törli, ha az ezt a példányt nyitja.
- **Átnevezés** (N6): működik, ha csak a kis- és nagybetű változik.
- **Build** (N7): a `cargo fmt --check` is a kiadási ellenőrzések része.
- **Nézegető-teszt** (N3): az ablak a teszt alatt mindig felül marad, a 30 másodperces őrszál pedig leállítja, ha mégsem halad.

## [1.3.0] – 2026-12-03 – Képnézegető

### Hozzáadva
- **Teljes értékű képnézegető** (új oldal; kapcsoló: Beállítások → Funkciók → Képnézegető):
  - lapozás a mappa képei között (← →, szóköz, Home/End), természetes sorrendben („2” a „10” előtt), a szomszédos képek előre betöltve;
  - nagyítás egérgörgővel a mutató körül, húzással mozgatás, illesztés (0), 100 % (1), dupla kattintás: váltás a kettő között;
  - teljes képernyő (F11 / Enter, Esc), diavetítés (S, idő a beállításokban), forgatás és tükrözés (R, L, H, V), ami a fájlba is menthető;
  - bélyegképsáv (T), adatok és EXIF panel (I): név, mappa, méret, dátum, felbontás, formátum, fényképezőgép, expozíció, GPS;
  - törlés a Lomtárba megerősítéssel (Del), átnevezés (F2), másolás és áthelyezés mappába, megjelenítés a mappában, másolás vágólapra (Ctrl+C), megnyitás a szerkesztőben (E);
  - animált GIF lejátszása, az EXIF-tájolás alkalmazása (álló fotók állva jelennek meg).
- **Formátumok:** PNG, JPEG, GIF, BMP, TIFF, WebP, ICO, TGA, PNM, QOI, HDR, és a Windows kodekjeivel HEIC/HEIF, AVIF, JPEG XR, DDS, JPEG XL, valamint fényképezőgépes RAW (DNG, CR2, CR3, NEF, ARW, ORF, RW2), ha a Windows-bővítmény telepítve van.
- **Alapértelmezett képnézegető:** a Beállításokban a SlipTöff bejegyezhető képnézegetőként („Társítás” menü, Gépház → Alapértelmezett alkalmazások). A gomb megnyitja a Windows megfelelő oldalát, mert a Windows nem engedi, hogy egy program magát tegye alapértelmezetté. A bejegyzés a nézegető kikapcsolásakor és eltávolításkor törlődik.
- Duplán kattintott kép a nézegetőben nyílik meg; az Explorer „Szerkesztés SlipTöff-fel” parancsa továbbra is a szerkesztőt nyitja (`--edit`), a `--view` kapcsoló mindig a nézegetőt.

### Javítva
- **Telepítő** (audit-utóellenőrzés): a frissítés átmeneti mappái egyedi nevet kapnak, a felhasználó `<név>.old` / `<név>.new` mappáihoz nem nyúl.
- **Fájlok megnyitása** (audit-utóellenőrzés): a projekt-, útmutató- és .snagx-fájlok összes bejegyzése együtt is korlátozott (1 GiB), az útmutatók képei összesen legfeljebb 4 GiB memóriát foglalhatnak.
- Induláskor átadott fájl (dupla kattintás egy `.sliptoff` fájlon) után a program a megfelelő oldalon marad, nem ugrik vissza a Rögzítés oldalra.
- A CRT-effekt nem kerül a nézegetőben megjelenített fotókra.

## [1.2.1] – 2026-12-03 – Biztonsági és adatvédelmi javítások (audit)

A független audit (`AUDIT-1.2.0.md`) megállapításainak javítása.

### Biztonság és adatvédelem
- **Videófelvétel alatt nincs billentyűzetfigyelés** (K1). A videó melletti TXT-napló csak egérkattintásokat tartalmaz, és kikapcsolható.
- **Jelszóvédelem „fail-closed”** (M1). Titkosnak számít a mező, ha:
  - a UI Automation szerint jelszómező, vagy ha a lekérdezés hibázik;
  - a neve jelszóra, PIN-re vagy egyszer használatos kódra utal;
  - konzol- vagy terminálablakban gépelnek (ssh, sudo, `Read-Host` …).
  
  A fókuszt minden begépelt karakternél újra ellenőrzi, így az alkalmazás által áthelyezett fókuszt is észreveszi. Titkos mező szövege a memóriában sem marad meg, csak a karakterszám. A bankkártyaszámot és az IBAN-t kitakarja.
- **Telepítő:**
  - csak új, üres vagy korábbi SlipTöff-mappába telepít, más mappánál a 6-os kilépési kóddal leáll (M2);
  - frissítéskor és eltávolításkor a felhasználó saját fájljai megmaradnak;
  - gépszintű telepítés csak a Program Files alá lehetséges (K-2);
  - DLL-ek csak a System32-ből töltődnek, a grafikus DLL-ek késleltetve (M3);
  - az eltávolító ideiglenes másolata véletlen nevű mappába kerül (A-3).
- **Virtuális nyomtató:** csak az a felhasználó nyomtathat rá, akinek a postaládájába ír (K-3).
- **Aláírás** (K-4):
  - nem exportálható kulcs a Windows tanúsítványtárolóban, a régi .pfx és a jelszófájl törölve;
  - időbélyeg nélkül a build leáll;
  - az `uninstall.exe` külön alá van írva.
- **AltGr-rel gépelt karakterek** (például `@`) nem jelennek meg billentyűparancsként a videóban (K-1).
- **Fájlok megnyitása:** korlátozott méretű ZIP-bejegyzések és képek, így egy ZIP-bomba nem meríti ki a memóriát (K-8). A Markdown-exportban az elemnevek és leírások szövegként jelennek meg (A-6).
- **Tesztkampók:** a `SLIPTOFF_*` változók csak a külön tesztpéldánynál hatnak (A-7).

### Hozzáadva
- **Új kapcsolók a Beállítások → Funkciók részben** (K-5):
  - rajzeszközök (#7);
  - lépés elvetése (#15);
  - begépelt szöveg rögzítése (#17); bekapcsolva a felvételi sávon „GÉPELÉS” jelzés látszik;
  - kattintásonkénti TXT-napló;
  - rögzítés utáni műveletek (#4).
  
  A „Megnyitás vágólapról/fájlból” kapcsoló az Explorer „Szerkesztés SlipTöff-fel” menüpontját is kezeli (#1).

### Javítva
- Ha egyszerre több képet nyitsz meg „Szerkesztés SlipTöff-fel” paranccsal, mindegyik megérkezik: az első megnyílik, a többi mozgatható képként kerül bele. A példánynév a felhasználó SID-jét tartalmazza (K-9).
- A pánik szinkron módon a `crash.log` fájlba is bekerül (K-6).
- **Könyvtár:**
  - legfeljebb ~300 bélyegkép marad a GPU-n (LRU);
  - a keresés bélyegképek nélkül fut;
  - a dekódolás képkockánként korlátozott;
  - a rögzítés utáni QR-keresés háttérszálon fut (K-7).
  
  A tálcán futó példány memóriája (renderer) nem változott.
- A címkeszűrőben a `%` és a `_` szó szerinti karakter. A fájlnévsablon a fenntartott neveket (CON, NUL …) és a záró pontot is kezeli (A-5).
- **Reprodukálható build:**
  - nincsenek gépfüggő útvonalak a binárisban (A-1);
  - a portable ZIP rögzített időbélyegekkel készül (A-2).

## [1.2.0] – 2026-12-03 – 20 új funkció

Mind a 20 funkció külön kapcsolható a **Beállítások → Funkciók** részben, és magyarul, angolul, németül is elérhető. Alapból be vannak kapcsolva, kivéve azokat, amelyek az asztalt vagy a videót változtatják (asztal elrejtése, billentyűk a videóban, lépés-zoom).

### Hozzáadva
- **Kép megnyitása szerkesztésre:** `Ctrl+V` a főablakban megnyitja a vágólap képét; Explorerben a képeken „Szerkesztés SlipTöff-fel” parancs (a telepítő regisztrálja).
- **Képernyőre tűzés:** a kép keret nélküli, mindig felül lévő ablakként marad a képernyőn (átlátszóság, nagyítás, mozgatás); rögzítés után automatikusan is kérhető.
- **Gyorspanel rögzítés után:** lebegő bélyegkép a sarokban (másolás, mentés, szerkesztés, tűzés, bezárás), a kép egérrel más programba húzható.
- **Rögzítés utáni automatikus műveletek:** tűzés, OCR szöveg vágólapra, QR-olvasás.
- **Színpipetta** önálló módként (`Ctrl+Alt+C`): nagyító, HEX/RGB vágólapra, színelőzmények.
- **QR-kód olvasás** a képről, offline (link megnyitása vagy szöveg másolása).
- **Új rajzeszközök:** szabadkézi toll (D), radír (U), ívelt nyíl (J); a lépésszám betűvel (A, B, C) vagy római számmal is kérhető.
- **Fájlnév- és mappasablonok:** `{date} {time} {year} {month} {day} {hour} {minute} {second} {app} {kind} {counter}`, almappa például év vagy alkalmazás szerint, élő példával.
- **HDR-helyes képernyőkép:** HDR-monitoron FP16 rögzítés és tónusleképezés, így a kép nem fakul ki.
- **Egykattintásos szépítés:** háttér, margó, árnyék, lekerekített sarok, arány (16:9 vagy négyzet).
- **Asztal elrejtése** rögzítés és felvétel közben (asztali ikonok).
- **Vonalzó (Y):** távolság pixelben, Δx/Δy és szög; az eredmény szerkeszthető vonal és felirat.
- **Összeomlásbiztos videófelvétel:** a felvétel 30 másodperces MP4-részekben készül, a végén minőségvesztés nélkül összefűzve. Összeomlás után a Videó oldal felajánlja a megmaradt részek helyreállítását.
- **Billentyűk a videóban:** a gyorsbillentyűk és különleges billentyűk (Ctrl+C, Enter, F5) felirata a kép alján. Sima gépelés nem jelenik meg, mert az jelszó is lehet.
- **Lépésrögzítő:**
  - utolsó lépés elvetése felvétel közben a sávról;
  - lépés-zoom: a lépéskép a kattintás környékére vágva;
  - **Tipp / Figyelem / Megjegyzés blokk** a lépések alatt, minden exportban;
  - **kézikönyv** több mentett útmutatóból („Kézikönyv…”): fejezetek, tartalomjegyzék (a PDF-ben oldalszámmal), minden fejezet új oldalon;
  - **export animált GIF-ként és rövid MP4-ként** (lépésenként 3 mp).

## [1.1.0] – 2026-12-03 – Automatikus útmutató

### Hozzáadva
- **A lépésrögzítő automatikusan megírja az útmutatót** abból, ami a képernyőn, az egérrel és a billentyűzettel történik. Generatív AI nincs benne: UI Automation adatokból és nyelvi sablonokból dolgozik, magyarul, németül és angolul.
  - **Mondatok elemtípus szerint**, például „Klicken Sie auf die Schaltfläche „Speichern“.”, „Válassza a „Mentés másként” menüpontot.” vagy „Wechseln Sie zur Registerkarte „Ansicht“.”. Ha az ablak változik, a mondat az ablak nevével kezdődik.
  - **Billentyűzet:**
    - a begépelt szöveg ahhoz a mezőhöz kerül, amelybe írták („Kattintson a „Név” mezőbe. Írja be: „Anna”. Ezután nyomja meg az Enter billentyűt.”);
    - jelszómezőből soha nem kerül szöveg rögzítésre, csak annyi, hogy „Írja be a jelszót.”;
    - billentyűparancsok (Ctrl/Alt/Win + billentyű) és különleges billentyűk saját lépésként, az ismétlések összevonva („Pfeil nach unten (3×)”);
    - a billentyűnevek az adott nyelven jelennek meg (Strg, Umschalt, Eingabetaste).
  - **Összevonások:** két gyors kattintás ugyanoda dupla kattintásként jelenik meg, a mezőbe kattintást és a gépelést egy lépés írja le.
  - **Kivágás:** a lépésképen alapból csak a használt ablak látszik, kapcsolóval a teljes képernyő is kérhető.
  - **Cím:** az útmutató címe az első használt ablakból készül.
- A kattintásonkénti szöveges napló a begépelt szöveget és a billentyűket is tartalmazza.

## [1.0.1] – 2026-12-03

### Hozzáadva
- **Kattintásonkénti szöveges napló (.txt):**
  - A lépésrögzítés végén automatikusan elkészül az export mappában (`SlipTöff_steps_<idő>.txt`).
  - Videófelvételnél a videó mellé kerül, azonos néven `.txt` kiterjesztéssel.
  - Minden kattintásnál benne van az időpont, a bal vagy jobb gomb, az alkalmazás és az ablak, a kattintott elem neve és típusa, a képernyő-pozíció és a lépés szövege.
  - Az útmutató TXT-be is exportálható.
- **OCR magyarul, németül és angolul:**
  - A telepítő mindhárom Windows OCR-csomagot felteszi, a hiányzó csomagok a Beállításokból is telepíthetők.
  - Új OCR-nyelvválasztó a Beállításokban (Automatikus / Magyar / Német / Angol). Automatikus módban mindhárom nyelvvel felismer, és a legjobb eredményt tartja meg.
- **Kódaláírás saját tanúsítvánnyal:**
  - `scripts/new-signing-cert.ps1` készíti el, a build-script automatikusan aláír vele, időbélyeggel.
  - Más gépek ezt nem fogadják el hitelesnek, ehhez egy hitelesítésszolgáltató tanúsítványa kellene.
- `scripts/test-admin.ps1`: az összes rendszergazdai ellenőrzés egyetlen UAC-engedéllyel:
  - telepítés minden felhasználónak, nyomtatóval és OCR-csomagokkal;
  - próbanyomtatás;
  - eltávolítás;
  - végül a nyomtató marad a mindennapi használatra.

### Javítva
- Az aláírt telepítő nem találta a beágyazott csomagot, mert az aláírás a fájl végére kerül. A csomag most az aláírás előtt is megtalálható.

## [1.0.0] – 2026-12-03 – M9 Telepítő és kiadás

### Hozzáadva
- **SlipTöff_Setup.exe**: saját, Rustban írt telepítő az alkalmazás design systemjével (logó, fényhatás, kikapcsolható CRT), magyarul, angolul és németül.
  - Telepítés csak a saját felhasználónak (rendszergazdai jog nélkül) vagy minden felhasználónak (UAC-cal), választható mappába.
  - Beállítható: Start menü, asztali ikon, indulás a Windows-zal (a tálcán), `.sliptoff`/`.slipguide` fájltársítás, „SlipTöff Printer” virtuális nyomtató, magyar OCR-nyelvi csomag.
  - A beágyazott csomagot SHA-256 ellenőrzi; sérült telepítő nem telepít.
  - Frissítés adatvesztés nélkül: a futó SlipTöff kilépési kérést kap, a helyreállító másolata megmarad. A csere `.new`/`.old` mappákkal történik, hiba esetén visszagörget. A frissítés a már nem kért elemeket (asztali ikon, autostart) eltávolítja.
  - Eltávolító a Windows Alkalmazások listájából, a felhasználói adatok megtartásával vagy törlésével. A rögzített képek és videók sosem törlődnek.
  - Csendes mód: `--silent` (`/S`, `/VERYSILENT`), `--per-user`/`--per-machine`, `--dir`, `--tasks`, `--lang`; eltávolításhoz `uninstall.exe --uninstall --silent [--purge]`. Kilépési kódok 0–5.
- **Hordozható ZIP** (`portable.flag`: minden adat a `Data\` mappában).
- Az alkalmazás és a telepítő ikonnal és verzióinformációval készül.
- A C-futtatókörnyezet statikusan linkelt, ezért nem kell VC++ redistributable.
- **Reprodukálható build:**
  - rögzített toolchain (`rust-toolchain.toml`), `--locked`;
  - a csomag ZIP-je rögzített időbélyegekkel készül;
  - `SHA256SUMS.txt`;
  - aláírás-előkészítés: `SIGN_CERT`/`SIGN_PASS` esetén signtool + RFC 3161 időbélyeg, mindkét exe-re.
- **Licencleltár:** `scripts/licenses.ps1` készíti a `docs/licenses.md` táblázatot (322 csomag) és a `THIRD-PARTY-LICENSES.txt`-t. Ellenőrzi az engedélylistát; minden függőség megfelel.
- Az alkalmazás megnyitja a parancssorban kapott fájlt. Ha már fut, a második indítás átadja neki a fájlt. A `--tray` kapcsolóval ablak nélkül indul (automatikus induláshoz).
- **Dokumentáció:** felhasználói kézikönyv magyarul, angolul és németül, fejlesztői dokumentáció, frissített README.
- Tesztek: `scripts/smoke-setup.ps1`, 33 ellenőrzés külön teszt-azonosítóval:
  - telepítés;
  - frissítés futó program mellett;
  - eltávolítás adatmegtartással és törléssel;
  - sérült csomag elutasítása;
  - hordozható ZIP.

## [0.9.0] – 2026-12-03 – M8 Integrációk

### Hozzáadva
- `sliptoff-share`: integrációk külső szolgáltatás és fiók nélkül.
- Szerkesztő **Küldés** menü:
  - **Word:** a kép a nyitott dokumentum kurzorához kerül, vagy új dokumentumba.
  - **PowerPoint:** az aktuális diára kerül, középre és a diához méretezve.
  - **Outlook:** új levél nyílik a képpel mellékletként; az elküldés a felhasználóé.
  - Az automatizálás COM-on keresztül történik, csak telepített asztali Office mellett jelenik meg.
- **Windows megosztás** (Teams, Posta, közeli megosztás és más fogadó alkalmazások).
- **Felhőmappák:** felismeri a OneDrive (személyes/munkahelyi), Dropbox, Google Drive és iCloud Drive mappáit. A kép a `SlipTöff` almappába kerül, a feltöltést a szolgáltató szinkronprogramja végzi. Felülírás nincs, sorszámot kap.
- **HTML megosztási oldal:** egyetlen önálló fájl a képpel, a megosztási link offline alternatívájaként.
- **Nyomtató-rögzítés:**
  - „SlipTöff Printer” virtuális nyomtató: a Windows beépített „Microsoft Print to PDF” illesztőprogramja egy fájlportra nyomtat. Telepítése és eltávolítása a Beállításokból indítható, a Windows rendszergazdai jogot kér hozzá.
  - A SlipTöff figyeli a postaládát: minden oldalból rögzítés lesz, a könyvtárba kerül, az első oldal megnyílik a szerkesztőben. A PDF-et a Windows.Data.Pdf rendereli.
- Tesztek: Word/PowerPoint élő automatizálás (`cargo test -p sliptoff-share -- --ignored`, rejtett új példánnyal, mentés nélkül), PDF-renderelés, felhőmappa-másolás, `scripts/smoke-print.ps1`.

## [0.8.0] – 2026-12-03 – M7 Fejlett képfeldolgozás (AI nélkül)

### Hozzáadva
- `sliptoff-vision::layout`: klasszikus képelemzés képernyőképekre – objektumfelismerés élképből (gombok, ikonok, panelek, szavak), egyszínű területek keresése (címsor, oldalsáv, kártyák), lyukkitöltés a környezetből, automatikus körbevágás, szabad képillesztés átfedéssel.
- Szerkesztő – **Okos mozgatás** eszköz (Q): kattintás egy objektumra (vagy téglalap húzása) → mozgatható kép lesz belőle, a helyét a környezete tölti ki; rámutatáskor kiemeli, mi kerülne kiemelésre; visszavonható.
- Szerkesztő – **Egyszerűsítés**: a képernyőkép egyszerű dobozokká és szövegsávokká alakítva, egy csoportban a kép fölé (törölhető, szerkeszthető objektumok).
- Szerkesztő – **Automatikus körbevágás** (egyszínű szegély levágása, a tűrés a háttér-eltávolítás csúszkája).
- Szerkesztő – **Illesztés átfedéssel**: egy másik kép hozzáillesztése a közös sávnál (alul/felül vagy oldalt, bármelyik sorrendben); a meglévő objektumok a helyükön maradnak.
- Mérés mintakészleten (40 generált párbeszédablak): gombok 126/126, szövegsorok 174/174; valódi 1800×1125-ös képernyőkép: felismerés ~22 ms, egyszerűsítés ~31 ms.

## [0.7.0] – 2026-12-03 – M6 Lépésrögzítő + dokumentáció

### Hozzáadva
- `sliptoff-steps`: lépésrögzítő alacsony szintű egérhookkal (WH_MOUSE_LL, külön szálon); bal és jobb kattintásonként a kattintott monitor képe, a kattintás helye, az alkalmazás és ablakcím, valamint a UI Automation szerinti elemnév és -típus.
- Lépésleírás-javaslat az elem nevéből és típusából, magyarul, angolul és németül („Kattintson ide: „Mentés” (gomb).”); szabadon átírható.
- Rögzítősáv a képernyő tetején (lépésszám, szünet, „lépés most” kattintás nélkül, Kész) – kimarad a lépésképekből; a SlipTöff saját ablakaira kattintás nem lesz lépés.
- Lépésrögzítő oldal: lépéslista bélyegképekkel, átrendezés, törlés, szövegszerkesztés, nagy előnézet; a lépés képe megnyitható a képszerkesztőben, majd visszavehető a lépésbe.
- Kattintás kiemelése (gyűrű) és automatikus számozás a képeken; a jelölő mérete a képernyőkép méretéhez igazodik.
- Sablonok: Klasszikus, Tömör (szöveg a kép mellett), Arculatos (színes fejléc); cégnév, arculati szín, logó – az új útmutatók alapértelmezéseként megjegyezve.
- Útmutató mentése és megnyitása: `.slipguide` (ZIP: guide.json + PNG-k); a megnyitás a Lépésrögzítő oldalra visz.
- Export: PDF (krilla, beágyazott Segoe UI, kijelölhető szöveg, oldaltörés, lábléc oldalszámmal), Word DOCX és PowerPoint PPTX (saját OOXML-író, külső függőség nélkül), önálló HTML (beágyazott képek), Markdown + képmappa.
- Rögzítés kezdőoldal: a Videó és a Lépésrögzítő kártya működik (eddig „tervezett” jelzéssel).
- Tesztek: 9 új egységteszt (mentés/betöltés, jelölő, PDF/DOCX/PPTX/HTML/MD), `scripts/smoke-steps.ps1` (saját tesztablak gombja, két valódi kattintás, mind az öt export).

### Módosítva
- Új Rust/clippy-lintekhez igazított kód (as_chunks, is_multiple_of stb.), viselkedés nem változott.

## [0.6.0] – 2026-12-03 – M5 Videószerkesztés

### Hozzáadva
- Videószerkesztő a Videó oldalon: előnézet, idővonal, képkockánkénti léptetés, vágópontok, kettévágás, klipek hozzáadása és összefűzése.
- Zoom-kulcsok (kijelölés az előnézeten, simított be/kiúszás) és automatikus zoom a felvétel kattintásnaplójából.
- Feliratok (beégetés a videóba és/vagy .srt), fejezetjelölők (`.chapters.txt`).
- Hagyományos spektrális zajszűrés (nem neurális).
- Export: MP4 (Media Foundation Sink Writer, H.264/AAC), GIF (tartomány, fps, szélesség), aktuális képkocka PNG-be.
- Videó képekből, mikrofonos narrációval.
- Webkamera: zöld háttér eltávolítása (chroma key).

### Javítva
- A 0.5.0-val készült felvételek fejjel lefelé kerültek az MP4-be (a Media Foundation alulról felfelé olvassa a sorokat). A felvevő mostantól megfordítja a sorokat; teszt ellenőrzi az irányt.

## [0.5.0] – 2026-12-03 – M4 Videófelvétel

### Hozzáadva
- `sliptoff-video`: Windows.Graphics.Capture képkockák → Media Foundation kódoló (H.264 vagy HEVC, hardveres gyorsítással, ha elérhető) → MP4.
- Hang: rendszerhang (WASAPI loopback) és mikrofon keverése 48 kHz-en, a felvételi órához igazítva (csend esetén is szinkronban marad), AAC.
- Videó oldal: terület/ablak vagy teljes képernyő felvétele, képkocka/mp, minőség, kódoló, visszaszámlálás, hangforrások, legutóbbi felvételek listája.
- Rögzítésjelző piros keret és vezérlősáv (idő, szünet/folytatás, leállítás, rajzolás) – mindkettő ki van zárva a felvételből (`WDA_EXCLUDEFROMCAPTURE`).
- Szünet: a szüneteltetett rész kimarad a videóból (teszttel igazolva).
- Kurzorkiemelés és kattintás-animáció a felvételben.
- Webkamera (Media Foundation) kép a képben: sarok, kör vagy téglalap, méret.
- Rajzolás a képernyőre felvétel közben (Shift: nyíl), a rajz a videóba kerül.
- Gyorsbillentyű: Ctrl+Shift+R – terület felvétele / leállítás.
- Tesztek: `cargo test -p sliptoff-video -- --ignored` (élő A/V felvétel, szünet), `scripts/smoke-video.ps1`.

## [0.4.0] – 2026-12-03 – M3 Könyvtár + OCR

### Hozzáadva
- `sliptoff-library`: SQLite-katalógus FTS5 teljes szöveges kereséssel (cím, alkalmazás, címkék, OCR-szöveg; ékezetfüggetlen, előtagos).
- Könyvtár oldal: keresés, szűrés típus / alkalmazás / időszak szerint, kedvencek, címkék, gyűjtemények, „megjelenítés a mappában”, felismert szöveg másolása.
- Automatikus felvétel minden mentett rögzítésről; induláskor a képernyőkép-mappa indexelése, hiányzó fájlok kiszűrése; háttér-OCR.
- `sliptoff-vision`: Windows.Media.Ocr (offline), szabályalapú érzékenyadat-felismerés (e-mail, telefon, IBAN mod-97-tel, bankkártya Luhn-nal, IP, URL, saját regex, OCR-tévesztések javítása), háttér-eltávolítás szegélyről indított kitöltéssel.
- Szerkesztő: szövegfelismerés, szöveg másolása, felismert szöveg szerkeszthetővé tétele, érzékeny adatok kitakarása egy kattintással, háttér-eltávolítás.
- Csoportos feldolgozás a könyvtárból: érzékeny adatok kitakarása új fájlba, export PNG-be.
- Drag-and-drop: könyvtárelemek és a szerkesztett kép áthúzhatók más alkalmazásokba; képek és projektek behúzhatók az ablakba.
- Összeomlás utáni helyreállítás (10 mp-enkénti automatikus mentés, indításkor felajánlva).
- `.snagx` import (best effort: ZIP-konténerből a legnagyobb kép; valódi Snagit-mintán nem tesztelve).
- Új tesztek: `scripts/smoke-library.ps1`, `scripts/smoke-recovery.ps1`.

## [0.3.0] – 2026-12-03 – M2 Szerkesztő

### Hozzáadva
- `sliptoff-doc` crate: egui-független dokumentummodell, raszteres renderelő (tiny-skia + Segoe UI betű), vászonműveletek, export.
- Export a megjegyzésekkel együtt: PNG, JPEG (92%), WebP (veszteségmentes), BMP, TIFF, GIF; vágólapra a renderelt kép kerül.
- `.sliptoff` projektformátum (ZIP: manifest + eredeti PNG + objektumok JSON), atomikus mentés; megnyitás projektből vagy képfájlból.
- Új eszközök: vonal (L), elmosás (B), végleges kitakarás (X), kivágás (C).
- Kép panel: forgatás 90°, tükrözés, átméretezés arányosan – az objektumok együtt mozognak, minden visszavonható.
- A pixeleffektek (pixelesítés, elmosás, kitakarás, nagyító) előnézete a végleges renderelővel készül, így a képernyő és az export egyezik.
- Szövegbuborék (K), nagyító (M), bélyegzők (G: ✔ ✖ ★ ! ? ➜ ♥ ⚠ ℹ ☺).
- Effektek exportáláskor: keret, árnyék, tépett szél (alul/jobbra/körben), margó és háttér; a projektfájlban is tárolva.
- Rétegsorrend (előre/hátra) és igazítás a vászonhoz.
- PDF export (veszteségmentes, saját író), AVIF (HEIF-konténer) és HEIC export (Windows WIC; HEIF/HEVC bővítmény kell).
- Többes kijelölés (Shift+kattintás, keretes kijelölés, Ctrl+A), csoportosítás (Ctrl+G / Ctrl+Shift+G).
- Pipetta (I), színkorrekció (fényerő, kontraszt, telítettség, gamma) – visszavonható.
- Képobjektum: kép beillesztése fájlból vagy vágólapról (Ctrl+V) – képek kombinálása.
- A rögzített egérmutató a szerkesztőben külön, mozgatható/törölhető objektum; a mentett PNG-n rajta marad.
- Rögzítési információ (dátum · alkalmazás · Windows-verzió) képre tehető szövegként.
- Gyorsstílusok (szín + vastagság) mentése, a beállításokban tárolva.

### Módosítva
- Az előzmények a képet is tárolják, így a vászonműveletek is visszavonhatók.

## [0.2.0] – 2026-12-02 – M1 Képrögzítés

### Hozzáadva
- Globális, módosítható gyorsbillentyűk (terület, teljes képernyő, egér alatti ablak, utolsó terület), ütközésjelzés.
- Overlay a teljes virtuális asztalon: terület, ablak (kattintás), UI-elem (Shift, UI Automation), több terület (Ctrl), fix méret, billentyűs pixelléptetés.
- Menürögzítés, kurzor rögzítése, ismétlődő rögzítés, profilok saját gyorsbillentyűvel, lebegő gyorsrögzítő panel.
- Görgetős rögzítés (automatikus/kézi, függőleges/vízszintes) illesztéssel, ragadós fejléc/lábléc kezelésével.
- Automatikus mentés PNG-be a beállított mappába, opcionális vágólap.
- Tesztscriptek: smoke-capture, smoke-hotkeys, smoke-scroll (a felhasználó beállításait és futó példányát nem érintik).

## [0.1.0] – 2026-12-02 – M0 Alap

### Hozzáadva
- Cargo workspace: `sliptoff-app`, `-ui`, `-i18n`, `-config`, `-capture`, `-editor`; nyelvi fájlok `i18n/{hu,en,de}/app.ftl`.
- Beállítások TOML-ban (`%APPDATA%\SlipToeff\settings.toml`), atomikus mentés, sérült fájl félretétele; hordozható mód (`portable.flag` → `Data\`).
- Beállítható mentési mappák (képernyőképek, videók, export): tallózás, megnyitás, visszaállítás.
- Első indításkor a Windows nyelvének felismerése és mentése.
- Napi rotált naplófájl (`%LOCALAPPDATA%\SlipToeff\logs`, 7 nap), pánik naplózása.
- Egypéldányos futás: második indítás az elsőt hozza előre.
- Tray-ikon menüvel (megnyitás, terület, teljes képernyő, kilépés), bezárás a tálcára (kapcsolható).
- Megjelenítő-választás: automatikus (OpenGL, tartalék: wgpu/DX12), OpenGL, wgpu.
- `scripts/build-release.ps1`, `scripts/smoke-shell.ps1`, `scripts/screenshots.ps1`; `docs/testing.md`.

### Módosítva
- A CRT-effekt guruló zöld „frissítési sávja” eltávolítva (felhasználói kérés); a CRT alapból bekapcsolva marad.
- Alapértelmezett megjelenítő: OpenGL (privát RAM 108 → 71 MB, üresjárati CPU ~0,1 %).
- Világos téma kiemelőszíne `#077A33` (4,9:1 kontraszt).

## [0.0.1-proto] – 2026-12-02

### Hozzáadva
- Tervezési dokumentumok: technológiai javaslat, architektúra, Snagit 2026.1 funkciómátrix, design system, ütemterv, installer-koncepció.
- Rust UI-prototípus (eframe 0.38): egyedi ablakkeret, indítóképernyő ASCII-logóval, navigáció, HU/EN/DE, sötét/világos téma, glow és CRT, kikapcsolható animációk; rögzítés (teljes képernyő, terület, ablak, késleltetés); szerkesztő 8 eszközzel, undo/redo idővonal, dokkolható panelek.
