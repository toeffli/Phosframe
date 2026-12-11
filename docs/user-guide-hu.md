# Phosframe – felhasználói kézikönyv

A Phosframe képernyőrögzítő, képszerkesztő és dokumentációkészítő Windows 11-re. Minden helyben, a gépeden történik: nincs fiók, nincs előfizetés, nincs telemetria, nincs beépített generatív AI. Semmi nem kerül fel az internetre, hacsak te nem küldöd el.

> **Korábbi neve SlipTöff volt (1.9.8-ig).** Az első indításkor a Phosframe átveszi a SlipTöff beállításait és könyvtárát, a telepítő pedig eltávolítja a régi programot. A `.sliptoff` projektek és `.slipguide` útmutatók a Megnyitás ablakból továbbra is megnyílnak, de dupla kattintásra már nem. Mentéskor viszont már Phosframe-formátumban íródnak, és ezután a régi SlipTöff 1.9.8 nem nyitja meg őket. A **hordozható** változat `Data` mappáját kézzel kell átmásolni a régi mappából az újba.

## 1. Telepítés

### Telepítővel (`Phosframe_Setup.exe`)
1. Indítsd el a telepítőt. A nyelv a Windows nyelvéből előre ki van választva (magyar, angol, német), a jobb felső sarokban átállítható.
2. **Hely**: „Csak nekem” (rendszergazdai jog nélkül, a felhasználói mappádba) vagy „Minden felhasználónak” (Program Files, a Windows rendszergazdai engedélyt kér). A mappa megváltoztatható.
3. **Beállítások**: Start menü (mindig), asztali ikon, indítás a Windows-zal (a tálcán, ablak nélkül), `.phosframe` és `.phosguide` fájlok megnyitása Phosframe-mel. „Minden felhasználónak” telepítésnél még: „Phosframe Printer” virtuális nyomtató és a magyar szövegfelismerő (OCR) csomag letöltése a Windows Update-ből.
4. **Frissítés**: az új telepítőt ugyanúgy futtasd. A futó Phosframe bezárását a telepítő kéri. A beállítások, a könyvtár és a rögzítések megmaradnak. Ha a csere közben hiba történik, a régi verzió visszaáll.

A telepítő nem igényel Visual C++ vagy más futtatókörnyezetet.

### Hordozható változat (`Phosframe_Portable_x64_<verzió>.zip`)
Csomagold ki bárhová, például pendrive-ra, és indítsd a `Phosframe.exe`-t. A `portable.flag` fájl miatt minden adat a program melletti `Data\` mappába kerül. A program nem ír a registrybe, nem állít be fájltársítást és automatikus indulást.

### Csendes telepítés (rendszergazdáknak)
```
Phosframe_Setup.exe --silent [--per-user | --per-machine] [--dir "C:\Út\Phosframe"] [--tasks assoc,desktop,autostart,printer,ocr] [--lang hu|en|de]
```
`/S` és `/VERYSILENT` is elfogadott. Ha a `--tasks` hiányzik, csak a fájltársítás készül el.
Kilépési kódok: 0 = rendben, 1 = hiba, 2 = megszakítva, 3 = a rendszergazdai engedélyt elutasították, 4 = a Phosframe fut és nem zárult be, 5 = sérült telepítő, 6 = a megadott mappa nem használható (nem üres és nem korábbi Phosframe-mappa, vagy gépszintű telepítés a Program Files-on kívül).

### Eltávolítás
Beállítások → Alkalmazások → Phosframe → Eltávolítás. Az eltávolító megkérdezi, megtartsa-e a felhasználói adatokat (beállítások, könyvtár-adatbázis, naplók). A rögzített képek és videók mindig a mappáikban maradnak.
Csendesen: `uninstall.exe --uninstall --silent [--purge]` (a `--purge` az adatokat is törli).

## 2. Első indítás

A Phosframe a tálcán (az értesítési területen) is fut. Az ablak bezárása alapból nem lép ki, csak elrejti az ablakot. Kilépni a tálcaikon menüjéből lehet. A nyelv, a téma (sötét/világos), az animációk, a fényhatás, az AS/400 pixelikonok és a CRT-effekt a **Beállításokban** állítható.

## 3. Rögzítés

| Mód | Alapértelmezett gyorsbillentyű |
|---|---|
| Terület (kijelöléssel, ablak- és objektumfelismeréssel) | `Print` |
| Teljes képernyő (a kurzor alatti monitor) | `Ctrl+Print` |
| Aktív ablak | `Shift+Print` |
| Utolsó terület ismétlése | `Ctrl+Shift+Print` |
| Videófelvétel indítása/leállítása | `Ctrl+Shift+R` |

A gyorsbillentyűk a Beállításokban átírhatók. Ha egy billentyűt már más program használ, ezt a Phosframe jelzi.

- **Terület**: húzással jelölsz ki. Az egér alatti ablakot vagy UI-elemet (gomb, panel) egy kattintással is kijelölheted. `Shift`: több terület egyszerre. Lehet fix méretű terület is, `Esc` = mégse.
- **Görgetős rögzítés**: hosszú oldalak és listák. A Phosframe görgeti a tartalmat, és összefűzi a képeket; a rögzített fej- és lábsávot csak egyszer veszi fel.
- **Menük**: a nyitott helyi menük is rögzíthetők.
- **Késleltetés, sorozat, profilok**: a Rögzítés oldalon. A profil egy elmentett mód, beállításokkal és saját gyorsbillentyűvel.
- **Lebegő panel**: mindig felül lévő gyorsrögzítő sáv (Beállítások).
- **Nyomtató-rögzítés**: bármely programból a „Phosframe Printer”-re nyomtatva a lapok képként érkeznek. A nyomtató a telepítőben vagy a Beállításokban állítható be, rendszergazdai joggal.

- **Színpipetta** (`Ctrl+Alt+C`): a nagyítóval kiválasztott szín a vágólapra kerül HEX, RGB vagy HSL formában (Beállítások → Funkciók), az utolsó színek a Rögzítés oldalon láthatók.
- **Vonalzó a kijelölés közben**: az **M** billentyűvel távolságot mérhetsz pixelben a kimerevített képernyőn; M vagy Esc: vissza a kijelöléshez.
- **Gyorspanel**: rögzítés után a sarokban lebegő bélyegkép (másolás, mentés, szerkesztés, tűzés), a kép egérrel más programba húzható.
- **Fájlnevek**: a Beállítások → Funkciók részben sablonnal (például `{app}_{date}_{counter}`) és almappával (például `{year}-{month}`).
- **HDR-monitoron** a kép nem fakul ki (tónusleképezés). Az asztali ikonok rögzítés közben elrejthetők.

Rögzítés után a kép a szerkesztőbe kerül. Ha be van kapcsolva, a vágólapra is, és automatikusan a képernyőkép-mappába is mentődik.

## 4. Képszerkesztő

Eszközök (gyorsbillentyű zárójelben): kijelölés (V), okos mozgatás (Q), nyíl (A), vonal (L), téglalap (R), ellipszis (E), szöveg (T), szövegbuborék (K), lépésszám (S), pecsét (G), kiemelő (H), nagyító (M), pixelezés (P), elmosás (B), kitakarás (X), pipetta (I), körbevágás (C).

- Az objektumok utólag is szerkeszthetők. Lehet őket csoportosítani, sorba rendezni és igazítani, a stílusok gyorsstílusként menthetők. Visszavonás és újra: `Ctrl+Z` és `Ctrl+Y`, előzménylista a jobb oldalon.
- **Kép panel**:
  - forgatás, tükrözés, átméretezés, keret, árnyék, tépett szél, színkorrekció, rögzítési adatok;
  - **szövegfelismerés (OCR)**: szöveg másolása, szerkeszthetővé tétele, érzékeny adatok kitakarása egy kattintással (e-mail, telefon, IBAN, bankkártya, IP, URL, saját minta);
  - **háttér eltávolítása**;
  - **képfeldolgozás**: automatikus körbevágás, egyszerűsítés, okos mozgatás;
  - **képek kombinálása**: fájlból vagy vágólapról, illesztés átfedéssel.
- **Okos mozgatás** (Q): kattints egy gombra, ikonra vagy szövegre, és mozgatható kép lesz belőle, a helyét a környezete tölti ki. Húzással téglalap is kijelölhető.
- **Egyszerűsítés**: a képernyőképből egyszerű dobozok és szövegsávok lesznek, például dokumentációhoz, ahol a részletek nem fontosak. Az eredmény egy szerkeszthető objektumcsoport.
- **Mentés**: projekt (`.phosframe`, később szerkeszthető), exportálás PNG, JPEG, BMP, TIFF, WebP, GIF, AVIF, HEIC (Windows HEVC-bővítménnyel) és PDF formátumba, másolás, áthúzás más programba.
- **Küldés**:
  - Word, PowerPoint vagy Outlook (csak telepített asztali Office mellett);
  - Windows megosztás (Teams, Posta, közeli megosztás);
  - felhőmappák (OneDrive, Dropbox, Google Drive, iCloud);
  - önálló HTML-oldal.
- Összeomlás után a Phosframe felajánlja a félbehagyott munka visszaállítását.

### Új eszközök és funkciók (1.2.0)
- **Szabadkézi toll** (D), **radír** (U), **ívelt nyíl** (J), **vonalzó** (Y: távolság pixelben, Δx/Δy, szög). A lépésszám betűvel vagy római számmal is kérhető.
- **Szépítés** (Kép panel): egy kattintással háttér, margó, árnyék, lekerekített sarok, és ha kell, 16:9 vagy négyzetes arány.
- **QR-kód olvasása** a képről (link megnyitása vagy szöveg másolása).
- **Tűzés**: a kép mindig felül lévő ablakként a képernyőn marad. A jobb klikk menüben **átkattinthatóvá** tehető: a kattintás az alatta lévő ablakhoz jut, a Ctrl+Shift nyomva tartásával újra megfogható.
- **Megnyitás vágólapról**: `Ctrl+V` a főablakban; Explorerben a képeken „Szerkesztés Phosframe-mel”.

## 4a. Képnézegető

A Phosframe képnézegetőként is használható (Beállítások → Funkciók → Képnézegető). Egy duplán kattintott kép itt nyílik meg, a mappa többi képével együtt.

- **Lapozás:** ← → (vagy szóköz), Home/End, illetve a bélyegképsáv (T).
- **Nagyítás:** egérgörgő (a mutató körül), húzással mozgatás, 0 = illesztés, 1 = 100 %, dupla kattintás = váltás.
- **Teljes képernyő:** F11 vagy Enter, kilépés: Esc. **Diavetítés:** S (képenkénti idő a Beállításokban).
- **Forgatás, tükrözés:** R / L, H / V. A „⋯” menüben a fájlba is menthető, minőségvesztés nélkül: JPEG-nél csak a tájolási adat változik, állóképes PNG-nél (EXIF nélkül) ugyanazok a pixelek és minden kiegészítő adat (szöveg, felbontás, színprofil) íródnak ki. Más formátum így nem menthető, azokat a szerkesztőből lehet exportálni.
- **Adatok és EXIF:** I. **Törlés a Lomtárba:** Del (megerősítéssel; Lomtár nélküli meghajtón külön kérdez a végleges törlésről), **átnevezés:** F2, másolás vagy áthelyezés mappába, megjelenítés a mappában, **másolás vágólapra:** Ctrl+C, **szerkesztés:** E.
- **Formátumok:** PNG, JPEG, GIF (animálva), BMP, TIFF, WebP, ICO, TGA, QOI, HDR; a Windows bővítményeivel HEIC, AVIF, JPEG XR, JPEG XL, DDS és RAW.
- **Alapértelmezett képnézegető:** Beállítások → Funkciók → „Bejegyzés képnézegetőként”, majd „Beállítás alapértelmezettként…”. A Windows Gépházában válaszd ki a Phosframe-et a kívánt fájltípusokhoz. Az Explorer „Szerkesztés Phosframe-mel” parancsa továbbra is a szerkesztőt nyitja.

## 5. Könyvtár

Minden mentett rögzítés bekerül a könyvtárba. Kereshetsz benne címre, alkalmazásra, címkére és a képeken felismert szövegre is. Szűrhetsz típus, alkalmazás és időszak szerint, megjelölheted a kedvenceket, és gyűjteményeket hozhatsz létre. Több elemen egyszerre is dolgozhatsz: érzékeny adatok kitakarása, export.

## 6. Videó

- **Felvétel**: terület, ablak vagy teljes képernyő. Választható a képkocka/mp, a minőség, a H.264 vagy HEVC kódolás, a rendszerhang és a mikrofon, a kurzorkiemelés, a kattintásanimáció és a webkamera képe a képben (kör vagy téglalap, zöld háttér eltávolítása).
- A felvétel közben egy piros keret és egy vezérlősáv látszik, ezek nem kerülnek a videóba. A szüneteltetett részek kimaradnak a videóból, és felvétel közben a képernyőre is rajzolhatsz.
- **Szerkesztő**: vágás, darabolás, összefűzés, nagyítás (kézi és a kattintásokból automatikus), feliratok (beégetve vagy SRT-fájlban), fejezetjelölők, zajszűrés.
- **Összeomlásbiztos felvétel**: a felvétel részekben készül, összeomlás vagy áramszünet után a Videó oldal felajánlja a megmaradt részek helyreállítását. **Billentyűk a videóban**: a gyorsbillentyűk (pl. Ctrl+C, Enter) felirata a kép alján; sima gépelés soha nem látszik.
- **Export**: MP4, GIF, vagy az aktuális képkocka képként. Képekből narrációval is készíthető videó.

## 7. Lépésrögzítő (útmutatók)

1. **Lépésrögzítés indítása**: a Phosframe ablaka elrejtőzik, felül megjelenik egy kis sáv.
2. Végezd el a folyamatot. Minden bal- és jobbkattintás egy lépés lesz, képernyőképpel és a kattintott elem nevéből javasolt szöveggel. A „Lépés most” gomb kattintás nélkül rögzít egy lépést. A sávra kattintás nem lesz lépés.
   A Phosframe a billentyűzetet is figyeli. A begépelt szöveg ahhoz a mezőhöz kerül, amelybe írtad; jelszómezőből soha nem rögzít szöveget. A billentyűparancsok (pl. Ctrl+S) külön lépést kapnak, és a mondatok elemtípus szerint, az ablak nevével készülnek. A lépésképen alapból csak a használt ablak látszik (Dokumentum → kapcsoló).
3. A **Kész** után a lépések sorrendje, szövege és képe szerkeszthető. A kép a képszerkesztőben is módosítható, utána vissza kell venni a lépésbe.
4. A dokumentum beállításainál megadhatod a címet, a bevezetőt, a sablont (Klasszikus, Tömör, Arculatos), a cégnevet, az arculati színt, a logót és a kattintásjelölést.
5. **Export**: PDF, Word (DOCX), HTML, Markdown, PowerPoint (PPTX), TXT, animált GIF vagy rövid MP4-videó (lépésenként 3 mp). Az útmutató `.phosguide` fájlként menthető.
   - **Tipp / Figyelem / Megjegyzés**: a lépés részleteinél választható blokk, amely a lépés alatt kiemelt dobozként jelenik meg minden exportban.
   - **Kézikönyv…**: több mentett útmutatót fűz össze egy dokumentummá. Minden útmutató egy fejezet lesz, az elején tartalomjegyzékkel (a PDF-ben oldalszámmal). A fejezetcímek a dokumentum beállításainál átírhatók.
   - Felvétel közben a sávon az **utolsó lépés elvethető**, ha félrekattintottál.
6. **Szöveges napló**: minden rögzítés végén elkészül az export mappában egy `.txt` fájl, amely kattintásonként rögzíti az időpontot, a gombot, az alkalmazást és az ablakot, a kattintott elemet, a pozíciót és a lépés szövegét. Videófelvételnél ez a videó mellé kerül, azonos néven.

### Kompakt sáv
A főablak egy vékony, mindig felül lévő sávvá csukható: a címsor sáv-gombjával vagy a **Ctrl+Alt+B**-vel. A sáv gombjai és sorrendje a Beállítások → Funkciók → Kompakt sáv részben választható; ami nem fér ki, a „…” menüben van. A fogantyújánál húzható, a képernyő széléhez tapad, és monitoronként megjegyzi a helyét. Felvétel közben az időt, a szünet- és stop gombot, a mikrofont (kattintásra némítható) mutatja, lépésrögzítésnél a lépésszámot. A sáv soha nem kerül rá a képernyőképekre és a felvételekre. Visszanyitás: ⤢ gomb, dupla kattintás a fogantyún vagy újra Ctrl+Alt+B. **Profilok** (Képek, Videó, Dokumentálás, saját): a sáv bal szélén lévő betűvel válthatók. Beállítható a gombméret, a feliratok, a halványítás, amíg nincs fölötte az egér, az elrejtés teljes képernyős programoknál, és az utolsó rögzítés bélyegképe a sáv végén (kattintás: szerkesztő, húzás: másik programba).

**Windows-tálca:** ha az egér a Phosframe tálcagombja fölött áll, az előnézet alatt legfeljebb 7 rögzítőgomb jelenik meg; a tálcagomb jobb klikk menüje (jump list) a rögzítési módokat kínálja, akkor is, ha a Phosframe nem fut. Felvétel közben pötty jelenik meg a tálcagombon, exportnál haladásjelző. Mindhárom kikapcsolható a Kompakt sáv beállításai között.

A **tálcaikon** felvétel közben piros, szünetben sárga pöttyel jelez; a bal, középső és dupla kattintás művelete állítható. Windows 11-en az új ikonok a ^ alá kerülnek: onnan a tálcára húzva mindig látszik.

### Kezelőfelület (1.9)
A Phosframe megjegyzi az ablak méretét és helyét. Tabbal minden gomb elérhető, Enterrel vagy Szóközzel működtethető. A hibaüzenet addig kint marad, amíg be nem zárod, és a „Másolás” gombbal kimásolható. A szerkesztő ritkán használt eszközei a „…” gomb alatt vannak, a Lépésrögzítő formátumai az „Exportálás ▾” menüben. Mindkettő kikapcsolható a Funkciók között.

### Funkciók be- és kikapcsolása
A Beállítások → **Funkciók** részben minden kiegészítő funkció külön kapcsolható.

## 8. Adatvédelem

- Minden feldolgozás helyben történik: OCR (Windows), szövegfelismerés, objektumfelismerés, videókódolás.
- Csak akkor kerül ki adat a gépről, ha te küldöd el. Például Teamsbe a Windows megosztással, vagy egy felhőmappába, amelyet a szolgáltató programja szinkronizál.
- Felvétel közben a rögzítést piros keret jelzi.
- A kitakarás végleges: exportáláskor a kitakart terület pixelei felülíródnak, nem csak le vannak takarva.
- **Billentyűzet:** videófelvétel alatt a Phosframe nem figyeli a billentyűzetet. A videó melletti szöveges napló csak egérkattintásokat tartalmaz, és kikapcsolható (Beállítások → Funkciók → Kattintásonkénti szöveges napló).
- **Lépésrögzítés:** a begépelt szöveg csak akkor kerül a lépésekbe, ha ez be van kapcsolva (a felvételi sávon ilyenkor a „GÉPELÉS” jelzés látszik). Jelszómezőből, konzolablakból (például ssh, sudo, PowerShell) és olyan mezőből, amelynek neve jelszóra vagy PIN-kódra utal, soha nem rögzít szöveget, és ha nem tudja eldönteni, inkább nem rögzít. A bankkártyaszámot és az IBAN-t kitakarja.

## 9. Hibaelhárítás

- **OCR-nyelv**: Beállítások → Szövegfelismerés nyelve: Automatikus (a telepített magyar, német és angol csomag közül a legjobb eredmény), vagy egy rögzített nyelv. A hiányzó csomagok a Beállításokból is telepíthetők.
- **Magyar szöveget nem ismer fel**: kell hozzá a Windows magyar OCR-csomagja. Telepíthető a telepítőben („Minden felhasználónak” módban), vagy rendszergazdai PowerShellben: `Add-WindowsCapability -Online -Name "Language.OCR~~~hu-HU~0.0.1.0"`.
- **HEIC-mentés nem érhető el**: kell hozzá a Microsoft Store-ból a „HEVC Video Extensions”. Helyette AVIF is használható.
- **Grafikai hiba**: Beállítások → Megjelenítő: OpenGL vagy DirectX 12, majd indítsd újra.
- **Naplók**: `%LOCALAPPDATA%\Phosframe\logs`, a telepítőé: `%TEMP%\Phosframe_Setup.log`.
- **Adatok helye**: beállítások `%APPDATA%\Phosframe\settings.toml`, könyvtár és naplók `%LOCALAPPDATA%\Phosframe`. Hordozható módban minden a `Data\` mappában van.
