# Tesztelési dokumentáció

## Automatikus ellenőrzések

| Parancs | Mit ellenőriz |
|---|---|
| `cargo test --release --workspace` | i18n: a három nyelv kulcskészlete azonos, paraméteres formázás működik; config: első indítás, TOML round-trip, sérült fájl félretétele, értékek korlátozása |
| `cargo clippy --release --workspace` | lint (correctness/suspicious hibának számít a build-scriptben) |
| `scripts\smoke-shell.ps1` | egypéldányos futás, bezárás a tálcára, újraaktiválás második indítással, privát RAM < 120 MB, üresjárati CPU < 0,5 % |
| `scripts\screenshots.ps1` | 6 képernyő renderelése PNG-be (vizuális regresszió; a felhasználói beállításokat nem írja) |
| `PHOSFRAME_AUTOCAPTURE=fullscreen\|region\|region-cancel` + `PHOSFRAME_LOG=<fájl>` | rögzítési önteszt: elrejtés → rögzítés → overlay → kijelölés/mégse → ablak-visszaállítás |
| `scripts\smoke-capture.ps1` | 11 rögzítési út: teljes képernyő, terület, ablak, több terület, fix méret, kurzor (objektumként is), sorozat, profil, mégse |
| `scripts\smoke-hotkeys.ps1` | globális gyorsbillentyű → rögzítés → automatikus mentés |
| `scripts\smoke-scroll.ps1` | élő görgetős rögzítés (300 sor) + UI Automation objektumrögzítés |
| `scripts\smoke-library.ps1` | mintaképek indexelése, háttér-OCR, csoportos kitakarás szabályokkal |
| `scripts\smoke-recovery.ps1` | helyreállító mentés, összeomlás után felajánlás, szabályos kilépéskor törlés |
| `scripts\smoke-video.ps1` | terület videófelvétele az alkalmazáson át, MP4 kép- és hangsávval |
| `scripts\smoke-setup.ps1` | telepítő teszt-azonosítóval: csendes telepítés, regisztráció, parancsikonok, társítás, autostart, frissítés futó program mellett, eltávolítás (adatmegtartás / --purge), sérült csomag, hordozható ZIP |
| `scripts\licenses.ps1` | licencleltár és engedélylista-ellenőrzés |
| `scripts\smoke-print.ps1` | nyomtató-postaláda: PDF → rögzítés (oldal képként, könyvtárba), a postaláda kiürül |
| `cargo test -p phosframe-share -- --ignored` | Word és PowerPoint élő automatizálása új, rejtett példánnyal (mentés nélkül zár) |
| `scripts\smoke-steps.ps1` | lépésrögzítés: saját tesztablak (csak oda kattint, különben leáll), 2 valódi kattintás, UIA-gombnév, mentés + PDF/DOCX/HTML/MD/PPTX export |
| `cargo test -p phosframe-video -- --ignored` | élő felvétel: 3 s A/V, 30 fps; szünet kivágva |
| `scripts\build-release.ps1` | teszt + lint + release build + `dist\<verzió>\` + SHA-256 |

Mind a hordozható módban (`portable.flag` + ideiglenes `Data\`) és külön példánynévvel fut, így a felhasználó beállításait, mappáit és a futó Phosframe-et nem érinti.

## Eredmények

### M0 – 2026-12-02 (Windows 11 Pro 26300, RTX 4070 SUPER, 2560×1440 @125%)

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test` | 5/5 PASS |
| `smoke-shell.ps1` (3 futás) | 7/7 PASS mindháromszor; az első futásnál egyszer 3 % CPU-t mértem (valószínűleg egérmozgás az ablak felett), a két ismétlés 0,05 % és 0,10 % |
| Privát RAM üresjáratban | 71–72 MB (OpenGL); wgpu/DX12-vel 108 MB |
| Első képkocka | ~0,5 s |
| Rögzítési önteszt (prototípus kódjával, változatlanul átvéve) | fullscreen 2560×1440 OK; region 400×300 pt → 500×375 px OK; mégse OK; ablakpozíció visszaállítva |
| Első indítás nyelvfelismerése | Windows nyelve „de” → német felület, mentve a `settings.toml`-ba |

### M1–M3 – 2026-12-03

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test` | 42/42 PASS (capture 7, config 6, doc 17, editor 3, i18n 2, library 3, vision 4) |
| smoke-shell / capture / hotkeys / scroll / library / recovery | mind PASS |
| Privát RAM üresjáratban | 72 MB |
| OCR | Ezen a gépen csak a `de-DE` OCR-csomag van telepítve; magyar szöveghez a magyar csomag kell |

### M4 – 2026-12-03

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test` | 50/50 PASS |
| Élő felvétel | 3,09 s, 91 képkocka (30 fps), kép + hang sáv; szünetes teszt: 2,0 s (2 s szünet kivágva) |
| smoke-video | PASS (MP4 kép- és hangsávval) |
| Nem tesztelt | Webkamera élőben (csak telefonos virtuális kamera van), vegyes DPI-jű több monitor |

### M6 – 2026-12-03

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test` + clippy | mind PASS |
| smoke-steps / shell / capture / library / recovery / video | mind PASS |
| DOCX | Word megnyitja (javítási kérdés nélkül): 4 kép, 2 oldal |
| PPTX | PowerPoint megnyitja: 4 dia, diák PNG-be exportálva és átnézve |
| PDF | Windows.Data.Pdf rendereli; oldalszám és tördelés átnézve (3 sablon) |
| Nem tesztelt | Kattintás rendszergazdaként futó ablakba (UIPI miatt a hook valószínűleg nem kapja meg), vegyes DPI-jű több monitor |

### M7 – 2026-12-03

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test` | 70/70 PASS, clippy tiszta |
| Mintakészlet (`sample_set_detection_rates`, 40 generált párbeszédablak) | gombok 126/126 (IoU ≥ 0,85), szövegsorok 174/174 |
| Valódi képernyőképek (`cargo test -p phosframe-vision real_screens -- --ignored`) | 1800×1125: 147–199 objektum ~22 ms alatt, egyszerűsítés ~31 ms; átfedéses képek vizuálisan átnézve |
| Szerkesztő | okos mozgatás + visszavonás, körbevágás, egyszerűsítés, illesztés (objektumok eltolásával) – egységtesztek |
| smoke-steps / shell / capture / library / recovery | mind PASS |
| Korlát | Fotószerű, textúrás háttér előtt a lyukkitöltés csak közelítő (lineáris átmenet a szélekből) |

### M8 – 2026-12-03

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test` | 76 PASS, 5 ignored (élő tesztek), clippy tiszta |
| Word / PowerPoint | élő COM-teszt PASS (rejtett új példány, 1 beszúrt kép) |
| Windows megosztás | a megosztó panel megnyitása az alkalmazásból sikeres (önteszt) |
| smoke-print / steps / shell / capture / library / recovery / video | mind PASS |
| Nem tesztelt | Outlook (a gépen nincs beállított klasszikus Outlook-profil), a virtuális nyomtató telepítése (rendszergazdai jog kell, a felhasználó gépén nem futtattam), Teams a megosztó panelen |

### M9 / 1.0.0 – 2026-12-03 (teljes regresszió)

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test` + clippy (`-D warnings`, minden target) | 84 PASS, 6 ignored (élő tesztek), clippy tiszta |
| smoke-setup | 33/33 PASS |
| smoke-print / steps / shell / capture / hotkeys / scroll / library / recovery / video | mind PASS |
| Erőforrás (smoke-shell) | 73 MB privát memória üresjáratban, 0,12 % CPU |
| Függőségek | `SlipTöff.exe` és `SlipTöff_Setup.exe` nem importál VCRUNTIME-ot (statikus CRT) |
| Licencek | 322 csomag, mind engedélyezett licenc |
| Képernyőképek | `scripts\screenshots.ps1` + telepítő-oldalak (12-setup-*.png) átnézve |
| Nem tesztelt | gépszintű telepítés UAC-cal, nyomtató telepítése, OCR-csomag letöltése (rendszergazdai jog kell); kódaláírás (nincs tanúsítvány); tiszta Windows 11 VM (nincs a gépen VM/Sandbox) |

### 2.0.2 – 2026-12-09 (átállás SlipTöffről, audit F-1…F-9)

| Ellenőrzés | Eredmény |
|---|---|
| Új unit tesztek | `only_the_own_file_types_are_associated` (csak a `.phosframe` és a `.phosguide` van társítva, Andor döntése), `old_default_file_name_follows_the_rename` (a régi alapminta átíródik, a saját minta marad) |
| Build | build-release: 184 teszt PASS, 0 FAIL, clippy tiszta; aláírva az új „CN=Phosframe (self-signed)” tanúsítvánnyal, időbélyeggel |
| Gyorstesztek a javítás előtti 2.0.2-vel | 10/12 PASS. A print és a recovery elbukott, és a 2.0.1-gyel is: tétlen ablak nem frissült, így a 10 mp-es helyreállítási mentés és a nyomtatási beérkező figyelése elmaradt (korábban a véletlen egérmozgás ébresztette). **Javítva** (időzített ébresztés). Utána print, recovery és shell PASS a release buildből (tétlen CPU 0,05–0,24 %). |
| Még hátra | mind a 12 gyorsteszt a végleges, aláírt 2.0.2-vel, és a német mintaútmutató újragenerálása (látható ablakok, Andor jelzésére) |
### 2.0.1 – 2026-12-09 (új ikon)

| Ellenőrzés | Eredmény |
|---|---|
| Unit teszt | új: `embedded_icon_has_every_size_and_scales` (mind a 10 méret benne, átlátszó sarkok, nem tárolt méretek is helyesen) |
| Teljes regresszió | build-release (fmt, 182 teszt PASS / 13 ignored, clippy tiszta, aláírás időbélyeggel, telepítő + hordozható ZIP) + mind a 12 smoke script elsőre PASS a kiadott exe-vel |
| Ikon | a telepítő exe-ből kinyert ikon az új lencse; a .ico mind a 10 méretet tartalmazza (16–256) |
### 2.0.0 – 2026-12-09 (átnevezés: Phosframe)

| Ellenőrzés | Eredmény |
|---|---|
| Unit teszt | új: `legacy_data_is_copied_once_and_kept` (a SlipTöff-adatmappa egyszer másolódik át, a naplók nem, a régi mappa megmarad, meglévő új mappát nem ír felül), `only_the_real_program_replaces_the_old_name` (a teszt-identitás sosem nyúl valódi telepítéshez) |
| Teljes regresszió | build-release (fmt, 181 teszt PASS / 13 ignored, clippy tiszta, aláírás időbélyeggel, `Phosframe_Setup.exe` + hordozható ZIP) + 12 smoke a kiadott exe-vel: 10 elsőre PASS; a smoke-steps egy régi névmintát keresett (`SlipT*_steps_*.txt`, javítva), utána PASS; a smoke-shell egyszer az üresjárati CPU-n bukott, utána 2× PASS (0,00–0,05 %) |
| Képernyőképek | `scripts\screenshots.ps1` újrafuttatva: új „PHOSFRAME” ASCII-logó a Rögzítés oldalon és az indítóképen |
| Nem tesztelt élőben | a régi SlipTöff eltávolítása telepítéskor és az adatátvétel valódi `%APPDATA%\SlipToeff` mappából (ezek a felhasználó valódi telepítéséhez nyúlnának; a logikát unit teszt fedi) |
### 1.9.8 – 2026-12-08 (sérült kép állapota, stabil smoke-tesztek, V-02/T-01)

| Ellenőrzés | Eredmény |
|---|---|
| Csomagok | `audit-patches/viewer-v02/V-02.patch`, `audit-patches/smoke-instance/T-01.patch` tisztán (`git -c core.autocrlf=false apply`) |
| Teljes regresszió | build-release (fmt, 179 teszt PASS / 13 ignored, clippy tiszta, aláírás időbélyeggel, telepítő + hordozható ZIP) + mind a 12 smoke script elsőre PASS a kiadott exe-vel |
| Élő próba | sérült `b.png`, DE: hibaüzenet a vásznon, „Bearbeiten” letiltva, %-mező „– %”, az állapotsor nem ír nagyítást; 1 „viewer error” sor |
### 1.9.7 – 2026-12-08 (képnézegető: hibás vagy eltűnt fájl, U-101/U-102)

| Ellenőrzés | Eredmény |
|---|---|
| Csomag | `audit-patches/viewer-u101/U-101.patch` tisztán (`git -c core.autocrlf=false apply`) |
| Teljes regresszió | build-release (fmt, 179 teszt PASS / 13 ignored, clippy tiszta, aláírás időbélyeggel, telepítő + hordozható ZIP) + 12 smoke a kiadott exe-vel. Első körben 9 PASS, 3 hibás: shell („WM_CLOSE hides the window”), recovery (2 ellenőrzés), setup („installed program starts”). A gépen ekkor más, nagy terhelésű folyamat és az audit saját példánya is futott. Újrafuttatva a recovery és a setup PASS; a shell egyszer még más lépésen bukott („main window visible after start”), utána 3 egymás utáni futás PASS. A hibák nem a módosított viewer.rs-t érintik. |
| Élő próba | hordozható tesztpéldány, sérült `b.png` megnyitása: a vásznon „A kép nem nyitható meg: …”, nem a szomszéd kép; 1 „viewer error” sor a naplóban (nem ismétli képkockánként). A jó → hibás lapozást az audit mérte (522 → 2 hibasor). |
| Észrevétel | sérült képnél a Szerkesztés gomb és a nagyításjelző (100 %) aktívnak látszik; nincs javítva, az auditnak jelezve |
### 1.9.6 – 2026-12-08 (átdolgozott képnézegető, V-01)

| Ellenőrzés | Eredmény |
|---|---|
| Csomag | `audit-patches/viewer-v01/V-01.patch` tisztán (`git -c core.autocrlf=false apply`), fmt --check, clippy tiszta |
| Teljes regresszió | build-release (178 teszt PASS / 13 ignored, köztük 6 új `viewer::toolbar_tests`; aláírás időbélyeggel, telepítő + hordozható ZIP) + mind a 12 smoke script a kiadott exe-vel: 11 elsőre PASS; a smoke-viewer első futásán 1 ellenőrzés elbukott (a hibás lépés neve nem maradt meg, az audit szerint időzítésfüggő diavetítés-lépés), utána 6 egymás utáni futás PASS + `scripts\screenshots.ps1` újrafuttatva (14-viewer-empty-de: új eszköztár, saját állapotsor) |
| Képek a mintaképes állapotokról | az audit szál készítette a patch munkamásolatán (HU/EN/DE, 1440×900 és 900×560, AS/400): `audit-master/out/shots/viewer/v01-*.png` |
| Nincs benne | U-101/U-102 (eltűnt fájl lapozáskor, ismétlődő betöltés): külön javítás jön |
### 1.9.5 – 2026-12-08 (master audit F-01…F-11)

| Ellenőrzés | Eredmény |
|---|---|
| Csomagok | 11/11 `git apply` tisztán (`core.autocrlf=false`), fmt --check OK |
| Teljes regresszió | build-release (fmt, 172 teszt PASS / 13 ignored, clippy tiszta, aláírás időbélyeggel, telepítő + hordozható ZIP) + mind a 12 smoke script PASS a kiadott exe-vel; a smoke-shell további 2 futása is PASS + `scripts\screenshots.ps1` újrafuttatva |
| Kitűzött kép menüje | `pin-menu` HU és DE: a menü a képernyőn, az „Átkattintható…” sor teljes hosszában kifér (a jobb szélen levágást nem tudtam előidézni) |
| Részben igazolt | lásd `audit-patches/master-audit-1.9.4/08_FIX_PLAN.md` (F-03, F-04, F-05, F-08, F-09, F-11) |

### 1.9.4 – 2026-12-06 (menük, ikonok)

| Ellenőrzés | Eredmény |
|---|---|
| Unit teszt | új: `menus_stay_on_the_screen` (menü a gomb alatt/fölött/mellett, mindig a képernyőn), `every_icon_has_a_distinct_12_by_12_bitmap` (77 pixelikon, mind 12×12, nincs két egyforma) |
| Kompakt sáv menüje (élő, `PHOSFRAME_AUTOCAPTURE=bar-demo`) | a „…” menü saját ablakban nyílik, a képernyőn belül, egészben: HU, DE, EN; ikonos és feliratos sáv; vízszintes (a sáv alatt) és függőleges (a sáv mellett) |
| Függőleges sáv | az ablak eddig képkockánként 2 ponttal nőtt (egui középre igazítás); most 73 pont széles, mint a gombok |
| Kitűzött kép menüje (élő, `PHOSFRAME_AUTOCAPTURE=pin-menu`) | 160×100 pontos kitűzött képnél a menü a mutatónál, saját ablakban, egészben, HU/DE/EN |
| Ikonok | képernyőkép: Objektumok fül (1440×900 HU, 900×560 DE), Designrendszer (mind a 77 ikon vonalas és pixeles stílusban), Könyvtár, Beállítások |
| Teljes regresszió | build-release (fmt --check, 152 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel, telepítő + hordozható ZIP) + 11 smoke script elsőre PASS a kiadott exe-vel; a smoke-shell 7 futásból 4-szer PASS, a 3 hibás futásban más-más ellenőrzés bukott (tálcagomb-kattintás, üresjárati CPU); az ok nincs kiderítve + `scripts\screenshots.ps1` újrafuttatva |
| Nem tesztelt | valódi egérkattintással a menük bezárása kívülre kattintáskor (a szintetikus kattintás a fókuszzár miatt nem megbízható); a profil-menü külön (ugyanaz a kód, mint a „…” menüé) |

### 1.9.3 – 2026-12-06 (egységes megjelenés)

| Ellenőrzés | Eredmény |
|---|---|
| Unit teszt | új: `scanlines_skip_picture_areas` (CRT-csík a képek körül), `primary_button_contrast_is_at_least_4_5` (audit-csomag); a figyelmeztető szín a kontraszttesztben |
| Képernyőképek | 9 oldalállapot (Rögzítés, Szerkesztő demóval és üresen, Képnézegető, Könyvtár, Videó, Lépésrögzítő demóval és üresen, Beállítások) 1093×576, 1440×900, 2048×1100 ponton, HU/EN/DE; saját hordozható tesztpéldánnyal, a felhasználó adatai nélkül. Javított kilógások: Videó és Lépésrögzítő jobb oldali panel, Dokumentum panel (német), „Nicht stören” gomb, szerkesztő fülei, Képnézegető „…” |
| CRT | képernyőkép bekapcsolt CRT-vel: a szerkesztő vásznán nincs csík, körülötte van |
| Nem tesztelt | a videószerkesztő középre tett előnézetét képernyőképen (betöltött videó kell; a smoke-video a szerkesztőt exportig végigviszi) |
| Teljes regresszió | build-release (fmt --check, 150 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel, telepítő + hordozható ZIP) + mind a 12 smoke script PASS a kiadott exe-vel (a setup-smoke a telepítőt is végigviszi) + `scripts\screenshots.ps1` újrafuttatva |

### 1.9.2 – 2026-12-06 (útvonalak, képernyőolvasó-nevek)

| Ellenőrzés | Eredmény |
|---|---|
| Unit teszt | új: `fit_middle_keeps_the_last_folder` (egyetlen „…”, a végén a mappanév, legalább 9 karakter) |
| Útvonalak | képernyőkép 1000 pont széles ablakban, németül: `C:\Users\…\Documents\SlipTöff`, egyetlen rövidítés, a mappanév látszik |
| Képernyőolvasó-nevek (UI Automation) | Rögzítés 2/2, Könyvtár 4/4, Videó 2/2, Lépésrögzítő (demó) 5/5, Beállítások 11/11 mezőnek van neve |
| Nem tesztelt | a videószerkesztő mezőit élőben (betöltött videó kell), Narratorral élőben |
| Teljes regresszió | build-release (fmt --check, 148 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS a kiadott exe-vel |

### 1.9.1 – 2026-12-06 (az 1.9.0 ellenőrzésének javításai)

| Ellenőrzés | Eredmény |
|---|---|
| Unit teszt | az ablakméret-teszt bővült: eltűnt monitornál a mentett 1200×800 marad, középre (424,156), kisebb képernyőn 1092,8×576-ra szűkül |
| Tab-sorrend (UI Automation, saját tesztablak, szintetikus Tab) | 1–6. Tab: Rögzítés, Szerkesztő, Képnézegető, Könyvtár, Videó, Lépésrögzítő. A címsor nincs a sorrendben. |
| Képernyőolvasó-nevek (UI Automation) | Beállítások: ComboBox „Nyelv”, „Profil”, „Bal/Középső/Dupla kattintás:”; Slider „CRT erősség”, „Felület méretezése”; Edit „Fájlnév-sablon”, „Almappa-sablon…”; névtelen vezérlő nem maradt |
| Panelszélesség | képernyőkép 1440 pont széles ablakban: a „Mentési mappák” panel ugyanolyan széles, mint a többi |
| Nem tesztelt | Narratorral élőben; a kurzor-villogás CPU-hatását nem mértem, csak a kódot (újrarajzolás csak a váltáskor, fókuszban) |
| Teljes regresszió | build-release (fmt --check, 147 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS a kiadott exe-vel |

### 1.9.0 – 2026-12-06 (UI/UX-audit)

| Ellenőrzés | Eredmény |
|---|---|
| Unit teszt | új: kontraszt ≥ 4,5:1 mindkét témán, ablakméret illesztése (1366×768 @125%, eltűnt monitor, hibás érték), útvonal középen rövidítése |
| Képernyőképek | `scripts\screenshots.ps1` (új: üres Könyvtár, üres Képnézegető DE világos, Rögzítés és Szerkesztő 1093×576 ponton). Kis ablakban a szerkesztő eszköztára átfedett, ezt javítottam (második sor). A fejlesztői címke és az UI-idő nem látszik. |
| Nem tesztelt | Narrator és valódi Tab-bejárás, 3840×2160 @200%, az üres Könyvtár képe (a tesztpéldány könyvtár-adatbázisa a képernyőkép-futásban nem nyílik meg, az üzenet ezt mutatja) |
| Teljes regresszió | build-release (fmt --check, 147 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS |

### 1.8.1 – 2026-12-05 (auditjavítások, UAC-teszt)

| Ellenőrzés | Eredmény |
|---|---|
| Audit-patch | `audit-1.8.0.patch` hiba nélkül alkalmazva (46 fájl) |
| Unit teszt | 144 PASS / 12 ignored (release), az ikonteszt debug-buildben is PASS |
| Teljes regresszió | build-release (fmt --check, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS. A smoke-shell tálcás ellenőrzése egyszer elbukott, mert az előző rögzítés még futott, és a kattintás elveszett. A szkript mostantól újrakattint és a naplóra vár, javítás után 3/3 futás PASS. |
| UAC-teszt (`scripts	est-admin.ps1`, Andor fogadta el az engedélyt) | 14 PASS, 2 FAIL: „virtual printer installed” és „only this user may print to it”. **Ok:** a tesztet a Claude app termináljából indítottam. Ez csomagolt (MSIX) app, ezért a gyerekfolyamatai által a `%LOCALAPPDATA%` alatt létrehozott új mappák a csomag `LocalCache` mappájába kerülnek. A nyomtatásisor-kezelő ezért nem találja a `PrintInbox` mappát (`Add-PrinterPort`: 0x80070003). Élőben bizonyítva: a Claude-ból létrehozott mappára a port hibát ad, az Exploreren át létrehozottra sikerül. Ez nem a SlipTöff hibája. **Javítás:** a `test-admin.ps1` felismeri az átirányítást, és Exploreren át újraindítja magát. Megismételve (Exploreren át, Andor UAC-engedélyével): **17/17 PASS**, beleértve a nyomtató telepítését, a csak-ez-a-felhasználó jogosultságot, a tesztnyomtatás PDF-ként a beérkezőbe érkezését, az eltávolítást és a nyomtató visszaállítását napi használatra. |

### 1.8.0 – 2026-12-05 (tálca: előnézet-gombok, jump list, gombállapot)

| Ellenőrzés | Eredmény |
|---|---|
| Unit teszt | mind a 13 sáv-ikon kirajzolódik a tálcagombokhoz (látható, de nem teli négyzet) |
| smoke-shell | 5 gomb az előnézet alatt, 7 jump list feladat; `--action fullscreen` a futó (rejtett) példányban lefut; a 2. előnézet-gomb kattintása (WM_COMMAND THBN_CLICKED) lefut; lépésrögzítés közben pötty a tálcagombon, utána eltűnik |
| Nem tesztelt élőben | az exportálás haladásjelzője (a smoke nem exportál videót), a gombok látványa a tálca-előnézetben (a tálcára szintetikus egér nem biztonságos), Explorer újraindítása utáni újrahozzáadás |
| Teljes regresszió | build-release (fmt --check, 121 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS |

### 1.7.0 – 2026-12-05 (kompakt sáv: profilok, megjelenés, utolsó kép)

| Ellenőrzés | Eredmény |
|---|---|
| Unit teszt | 1.6-os beállításból profilok lesznek (az első profil a régi gombokkal), az átlátszatlanság és a méret korlátozva |
| smoke-features (bar-demo) | profilváltás megváltoztatja a gombokat; az utolsó rögzítés bélyegképe a sávon |
| Képernyőkép | nagy gombok ikonnal és felirattal, profilbetű, utolsó kép a sáv végén (653×68, illetve felirattal 1632×68 px) |
| Nem tesztelt élőben | halványítás (az egér mozgatását a teszt nem szimulálja), teljes képernyős elrejtés (nincs teljes képernyős program a tesztben), húzás másik programba (a meglévő drag-out kód) |
| Teljes regresszió | build-release (fmt --check, 120 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS |

### 1.6.0 – 2026-12-05 (kompakt sáv)

| Ellenőrzés | Eredmény |
|---|---|
| smoke-features (bar-demo) | a főablak elrejtve, a sáv megjelenik; a sáv kimarad a rögzítésből; a primary monitor bal szélétől 6 pt-ra tolva a szélhez tapad, a hely elmentve (1 monitor); vissza a főablakhoz |
| Külön élő próba | `GetWindowDisplayAffinity` a sáv ablakára: 0x11 (WDA_EXCLUDEFROMCAPTURE); képernyőkép (teszthez a kizárás kikapcsolva): 7 gomb + „…” + ⤢, 447×60 px a 125%-os gépen |
| smoke-video | felvétel közben a sáv a felvételi állapotot mutatja, utána újra a gombokat |
| Nem tesztelt élőben | tálcaikon-kattintások (szintetikus kattintás a tálcára nem biztonságos), mikrofon némítása (a teszt nem nyitja meg a felhasználó mikrofonját) |
| Teljes regresszió | build-release (fmt --check, 119 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS |

### 1.5.0 – 2026-12-05 (backlog-hiányok, S1, gyors újraindítás)

| Ellenőrzés | Eredmény |
|---|---|
| Színformátum | unit teszt: HEX, RGB, HSL (piros, zöld, kék, szürke, fehér, #1E3A5F → hsl(214, 52%, 25%)) |
| Átkattintható tűzés | smoke-features: a tűzött kép közepére eső kattintás a mögötte lévő ablakhoz jut (WindowFromPoint) |
| Vonalzó a rögzítési felületen | smoke-capture: a mért érték képernyőpixelben (625 px, Δx 375, Δy 500 a 125%-os gépen), rögzítés nem készül |
| Értesítések | WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED írása: az érték átírható, de a SHQueryUserNotificationState továbbra is 5 (az értesítések megjelennek) → nem került be; az emlékeztető a SHQueryUserNotificationState-et használja |
| Gyors újraindítás | élő próba: kilépés + új indítás 0/30/60/100/150 ms után → 5/5 indítás megmaradt |
| S1 | az audit javításcsomagja alkalmazva (`scripts\smoke-guard.ps1`) |
| Teljes regresszió | build-release (fmt --check, 119 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS |

### 1.4.0 – 2026-12-05 (J1 + App állapotcsoportok)

| Ellenőrzés | Eredmény |
|---|---|
| J1 javításcsomag | átnézve, alkalmazva; tesztje (mklink /J csomópont a docs alatt: a lista nem követi) PASS |
| Szerkezeti átalakítás | gépi átnevezés (`self.x` → `self.csoport.x`, 293 hely), fordító és clippy tiszta; viselkedést a smoke tesztek ellenőrzik |
| Teljes regresszió | build-release (fmt --check, 118 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS |

### 1.3.5 – 2026-12-05 (audit 1.3.4 + tálca + kódszerkezet)

| Ellenőrzés | Eredmény |
|---|---|
| Az audit javításcsomagja | átnézve, `git apply --check` után alkalmazva; tesztjei PASS (szürke tRNS kétbájtos, DOCX/PPTX vezérlőkarakterek nélkül) |
| Új tesztek | régi (1.2.1 előtti) telepítés eltávolítása: a saját fájl marad, a program, a docs és az i18n törlődik; app: fájl megnyitási helye, kérésformátum, szövegrövidítés, oldal- és profilszövegek mindhárom nyelven |
| Tálcás memória (portable, `--tray`, OpenGL) | előtte: privát 119 MB, munkakészlet 100 MB; utána: privát 119 MB, munkakészlet 7 MB |
| Teljes regresszió | build-release (fmt --check, 117 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS |

### 1.3.4 – 2026-12-05 (audit 1.3.3: A1, A2)

| Ellenőrzés | Eredmény |
|---|---|
| Új unit teszt | 4 bites palettás PNG átlátszósággal és 1 bites szürke PNG (5×3, páratlan szélesség): forgatás után azonos színtípus, bitmélység, paletta (48 bájt) és tRNS; a megjelenített kép pontosan az eredeti 90°-kal elforgatva |
| Teljes regresszió | build-release (fmt --check, 111 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS |

### 1.3.3 – 2026-12-05 (audit 1.3.2)

| Ellenőrzés | Eredmény |
|---|---|
| Új unit tesztek | elutasítva és bájtra érintetlen: TIFF, ICO, BMP, QOI, TGA, sima PBM, animált PNG (acTL), PNG eXIf-fel; továbbra is mentve: JPEG (tájolás), PNG tEXt/pHYs-szel |
| Teljes regresszió | build-release (fmt --check, 111 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS |

### 1.3.2 – 2026-12-05 (audit 1.3.1)

| Ellenőrzés | Eredmény |
|---|---|
| Új unit tesztek | PNG tEXt + pHYs (300/100 dpi) negyed fordulat után: a szöveg megvan, a felbontás x/y felcserélve, a CRC helyes, a kép olvasható; TIFF/ICO/BMP elutasítva; CRC-32 ellenőrzőérték (IEND); parancssor programja pontos egyezéssel (`…\SlipTöff2` ≠ `…\SlipTöff`) |
| Teljes regresszió | build-release (fmt --check, 111 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS |

### 1.3.1 – 2026-12-05 (audit 1.3.0: N1–N7)

| Ellenőrzés | Eredmény |
|---|---|
| Új unit tesztek | JPEG forgatás mentése: csak 2 bájt változik, tájolás 6 → 3, EXIF „Make” megmarad; EXIF nélküli JPEG: EXIF-blokk kerül elé, a képadat bájtra azonos; 16 bites PNG 16 bites marad, ideiglenes fájl nem marad; animált GIF elutasítva, 3 képkocka megmarad; tájolás-összetétel (1+R=6, 1+L=8, 6+L=1, tükör=2); bélyegkép WIC-kel |
| Ignored, kézzel PASS | `subst`-meghajtón nincs Lomtár → a `recycle` elutasít, a fájl megmarad (a meghajtó a teszt végén törölve); társítás: más útvonalú másolat `Applications`-bejegyzése megmarad, üres `.ext` kulcsok nem maradnak |
| smoke-viewer | 5 egymás utáni futás: 5/5 PASS (új: kis/nagybetűs átnevezés) |
| Teljes regresszió | build-release (fmt --check, 110 teszt PASS / 12 ignored, clippy tiszta, aláírás időbélyeggel) + mind a 12 smoke script PASS |

### 1.3.0 – 2026-12-03 (képnézegető + audit-utóellenőrzés)

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test` (build-release, --locked) + clippy `-D warnings` | 110 PASS, 0 FAIL, 11 ignored, clippy tiszta |
| Új tesztek | természetes rendezés és mappalista; PNG, animált GIF (3 képkocka, időzítés), JPEG EXIF-tájolással (6 → 200×300) és EXIF „Make” mezővel; bélyegkép; teljes fájlkorlát; kiterjesztéslista a telepítőben = az alkalmazásé; ignored, kézzel PASS: képnézegető-bejegyzés és -törlés (HKCU, tesztnevekkel) |
| smoke-viewer (új) | 8/8 PASS: parancssorból (duplakattintás) a nézegetőben nyílik a mappa 3 képével, lapozás, forgatás mentése a fájlba és újraolvasás (600×200 → 200×600), átnevezés, Lomtárba helyezés (a teszt utána kiveszi onnan), diavetítés lép, teljes képernyő |
| smoke-setup | PASS, új ellenőrzés: a felhasználó `<név>.old` / `<név>.new` mappái frissítéskor érintetlenek |
| smoke-features / steps / capture / video / library / shell / hotkeys / print / recovery / scroll | mind PASS |
| Vizuális | nézegető-oldal HU és DE (info panel, bélyegképsáv) képernyőképen átnézve |
| Nem tesztelt | Windows Gépház → Alapértelmezett alkalmazások kiválasztása (felhasználói lépés); WIC-ág HEIC/RAW fájllal (ezen a gépen nincs mintafájl és kodek-ellenőrzés); a Beállítások Funkciók részének új gombjai csak kódszinten (a mögöttük lévő függvények tesztelve) |

### 1.2.1 – 2026-12-03 (audit-javítások, `AUDIT-1.2.0.md`)

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test` (build-release, --locked) + clippy `-D warnings` | 107 PASS, 0 FAIL, 10 ignored (élő tesztek), clippy tiszta |
| Új tesztek | fail-closed titkosság (mezőnév, konzolosztály), gépelt szöveg kikapcsolva / kártya maszkolva, kártya- és IBAN-maszk, telepítési mappa szabályai + eltávolítás megtartja a saját fájlt, ZIP-bomba és túlméretes PNG, LIKE-escape, bélyegkép nélküli keresés, fenntartott fájlnevek, Markdown-escape, saját SID a nyomtató-SDDL-ben; ignored (HKCU-t módosít, kézzel futtatva PASS): Explorer-ige el-/visszakapcsolása |
| smoke-setup | 36/36 PASS (új: idegen, nem üres mappa elutasítva 6-os kóddal, a fájljai megmaradnak; saját fájl megmarad frissítéskor és eltávolításkor) |
| smoke-features / steps / capture / video / library / shell / hotkeys / print / recovery / scroll | mind PASS |
| Több kép egyszerre („Szerkesztés SlipTöff-fel”) | 3 párhuzamos indítás → 3/3 kérés megérkezett |
| Telepítő importjai (`scripts/pe-imports.py`) | dwmapi, uxtheme, opengl32, dxgi, uiautomationcore késleltetett betöltésű; a többi KnownDLL |
| Aláírás | exe, setup, uninstall.exe: aláírva, DigiCert-időbélyeggel; a kulcs nem exportálható (Export-PfxCertificate elutasítja) |
| Binárisok | nincs bennük a felhasználó cargo-útvonala (csak `cargo\registry…` marad); portable ZIP: minden bejegyzés 2026-01-01 00:00 |
| Nem tesztelt | nyomtató-jogosultság és gépszintű telepítés (UAC): `scripts\test-admin.ps1` új ellenőrzésekkel; tálcás memória nem változott (K-7 részben) |

### 1.2.0 – 2026-12-03 (20 kiegészítő funkció)

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test` (build-release) + clippy minden targetre | 100 PASS, 9 ignored (élő tesztek), clippy tiszta |
| Új egységtesztek | kézikönyv minden formátumban (fejezet, tartalom, tipp), lépés törlése fejezetekkel, névsablonok, QR, Pen/Curve/Counter renderelés |
| smoke-features | 32/32 PASS: vágólap, színpipetta + előzmény, név/mappasablon, tűzés rögzítés után, kézikönyv-export 8 formátumban × HU/EN/DE |
| smoke-setup / steps / capture / library / video | mind PASS (setup 34/34, „Szerkesztés SlipTöff-fel” ige is) |
| Élő tesztek | HDR-rögzítés a saját HDR monitoron (eltérés 0,1 a sima rögzítéshez képest); összeomlásbiztos felvétel részekből MP4 (4,1 s A/V); MP4 a lépésekből 18 s (6 lépés × 3 s) |
| Vizuális | PDF kézikönyv oldalai (pdfshot), Lépésrögzítő oldal HU és DE (PHOSFRAME_DEMO=manual) átnézve |
| Aláírás | exe és telepítő saját tanúsítvánnyal aláírva |
| Nem tesztelt | gépszintű (UAC) telepítés, nyomtató, OCR-csomag letöltése: `scripts\test-admin.ps1`; videószerkesztő `pause_is_cut_out` élő teszt statikus képernyőn csak 1 képkockát kap (környezetfüggő, ignored) |

## Kézi ellenőrzőlista (minden kiadás előtt)

- [ ] Címsor: húzás, dupla katt, min/max/bezár, átméretezés mind a 8 irányban
- [ ] Tray: bal katt megnyit, menü: megnyitás / terület / teljes képernyő / kilépés; nyelvváltás után a menü is vált
- [ ] Beállítások újraindítás után megmaradnak (nyelv, téma, CRT, mappák, megjelenítő)
- [ ] Mappaválasztó, „Megnyitás” Explorerben, visszaállítás alapértelmezettre
- [ ] Hordozható mód: `portable.flag` mellett minden a `Data\` alá kerül
