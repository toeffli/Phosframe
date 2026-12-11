# SlipTöff 1.2.0 – független audit

Dátum: 2026-12-03 · Vizsgált állapot: `C:\Projektek\SlipTöff` forrás + `dist\1.2.0` kiadás · A forráskódon nem módosítottam.

## Összefoglaló

A kódbázis rendezett: clippy és rustfmt tiszta, kevés `unwrap`, minden `unsafe` blokknál ott a SAFETY-megjegyzés, a fordítások teljesek. A projektszabályok teljesülnek: nincs Electron, nincs generatív AI, a buildben nincs hálózati crate, és a licencek az engedélylistán vannak. A tesztek és a kiadott bináris füstteszjei mind átmentek.

A legsúlyosabb gond az adatvédelem. **Minden videófelvétel alatt fut egy rendszerszintű billentyű- és egérnaplózó.** Ez a begépelt szöveget kikapcsolhatatlanul, titkosítatlan `.txt` fájlba írja a videó mellé. A jelszófelismerés több ponton „fail-open”: ha nem biztos, inkább rögzít. A telepítőben két magas súlyosságú hibát találtam: adatvesztést okozhat, és a gépszintű telepítésnél DLL-becsempészéssel támadható. A STATUS állítása, hogy „mind a 20 funkció kapcsolható”, nem igaz: 3 funkcióhoz nincs kapcsoló.

| Súlyosság | Darab |
|---|---|
| Kritikus | 1 |
| Magas | 3 |
| Közepes | 9 |
| Alacsony | 7 |

## Mit futtattam (ellenőrzött tények)

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test --workspace --release` | 100 PASS, 0 FAIL, 9 ignored (egyezik a `docs/testing.md`-vel) |
| Ignored élő tesztek: `live_record` (3), `hdr::live_compare` | 4/4 PASS |
| `cargo clippy --workspace --all-targets --release` | 0 figyelmeztetés |
| `cargo fmt --check` | tiszta |
| `scripts\smoke-features.ps1` a **kiadott** 1.2.0 portable binárison (scratch mappában) | 33/33 PASS (vágólap, pipetta, név/mappasablon, tűzés, kézikönyv-export 8 formátumban × HU/EN/DE) |
| SHA256SUMS vs. `dist\1.2.0` fájlok | mind egyezik |
| Authenticode (`Get-AuthenticodeSignature`) | aláírt, időbélyeggel, de státusz `UnknownError` (önaláírt, nem megbízható gyökér) |
| i18n: `app.ftl` kulcsok HU/EN/DE | 575/575/575, nincs hiányzó kulcs, a kódban használt kulcsok mind definiáltak |
| Indulás (portable, meleg) | ~140 ms a renderer-inicializálásig (napló), ablakleíró <400 ms |
| Memória, üresjárat | ablakkal 145 MB privát / 125 MB WS; csak tálcán (`--tray`) 133 MB privát |
| CPU, üresjárat | ablakkal 0,3% egy magon, tálcán 0% |
| Bináris | `SlipTöff.exe` 30,7 MB, setup 26,7 MB |

A gépszintű (UAC) telepítést, a nyomtatótelepítést és az Office-automatizálást nem futtattam élőben, mert ezek rendszert módosítanak.

---

## KRITIKUS

### K1 – Videófelvétel közben kikapcsolhatatlan billentyűnaplózás, a begépelt szöveg titkosítatlan fájlba kerül
- **Hely:** `crates/sliptoff-app/src/app/video_page.rs:141-148`, `crates/sliptoff-app/src/app.rs:1020-1050`, `crates/sliptoff-steps/src/export.rs:298-305`
- **Bizonyíték:** Minden felvétel indulásakor `Recorder::start_with(false, …)` fut, feltétel nélkül. Ez `WH_KEYBOARD_LL` és `WH_MOUSE_LL` hookot telepít (`recorder.rs:678+`). Leálláskor a `write_click_log` a teljes lépéslistát `<videó>.txt` fájlba írja a videó mellé. A `text_log` minden nem jelszónak jelölt mezőbe gépelt szöveget szó szerint kiír („Begépelve: „…””). Ezt semmilyen beállítás nem kapcsolja ki: a `keystrokes_video` kapcsoló csak a képernyőn megjelenő feliratot vezérli. A `keys.rs` fejkommentje szerint „plain typing never appears in the video (it could be a password)”, a mellékfájlba viszont bekerül. Ha a videómappa szinkronmappában van (OneDrive, Dropbox), a szöveg a felhőbe is felmegy.
- **Kockázat:** A felvétel alatt gépelt chatüzenetek, e-mailek, kártyaszámok, valamint a terminálban vagy a UIA által jelszónak nem jelölt mezőkben megadott jelszavak (lásd M1) olvasható szövegként a videó mellé kerülnek, és azzal együtt továbbmennek.
- **Javaslat:**
  1. Felvétel alatt csak egérkattintást naplózzon: ehhez nem kell billentyűhook, az auto-zoomhoz is elég.
  2. A szövegnapló legyen külön kapcsoló a Beállítások → Funkciók alatt, alapból kikapcsolva.
  3. Ha be van kapcsolva, a felvételi sáv jelezze, hogy gépelést is naplóz.
  4. A videónaplóból a begépelt szöveg alapból maradjon ki, csak a „Begépelve: (N karakter)” jelenjen meg.

---

## MAGAS

### M1 – A jelszóvédelem „fail-open”, és a lépésrögzítés begépelt szövege nem kapcsolható ki
- **Hely:** `crates/sliptoff-steps/src/recorder.rs:207-232` (`focused`), `:584-608` (`key`), `crates/sliptoff-app/src/app/steps_page.rs:378-397`
- **Bizonyíték:**
  1. A titkos mezőt kizárólag a UIA `CurrentIsPassword` jelzi. Konzolos jelszókérésnél ez soha nem igaz: `ssh`, `git` credential, `runas`, `Read-Host -AsSecureString`, WSL `sudo`. Egyes Java- és saját rajzolású vezérlőknél sem.
  2. Ha a UIA-hívás hibázik vagy időtúllépésbe fut, az `unwrap_or_default()` miatt `secret = false` lesz, vagyis a hiba rögzítést jelent.
  3. A titkosságot csak a gépelési sorozat **első** karakterénél vizsgálja. Ha az alkalmazás magától viszi tovább a fókuszt (OTP vagy PIN mezők, felhasználónév után a jelszómező), és közben nem volt kattintás, Tab vagy Enter, a jelszó az előző, nem titkos mező szövegéhez fűződik.
  4. Minden lépésrögzítés végén kikapcsolhatatlanul létrejön egy `Exports\SlipTöff_steps_<idő>.txt` a begépelt szövegekkel (`steps_page.rs:378`).
  5. A 17. funkció („Begépelt szöveg lépésként”) nem szerepel a Funkciók kapcsolói között.
- **Javaslat:**
  - Legyen fail-closed: UIA-hiba esetén `secret = true`.
  - A titkosságot vizsgálja újra fókuszváltáskor (`EVENT_OBJECT_FOCUS` WinEvent-hookkal) vagy karakterenként, ha változott az előtér-ablak vagy az elem.
  - A konzolablakokba (`ConsoleWindowClass`, `CASCADIA_HOSTING_WINDOW_CLASS`) gépelt szöveget kezelje titkosként.
  - Az elemnévben a „password/jelszó/Kennwort/PIN” szavakat is vegye figyelembe heurisztikaként.
  - Legyen kapcsoló a „gépelt szöveg rögzítése” és az „automatikus TXT-napló” funkcióhoz.
  - A begépelt szövegre fusson le a meglévő `sensitive.rs` szabályrendszer (kártya, IBAN), és a találatot maszkolja.

### M2 – A telepítő törölheti egy már létező mappa teljes tartalmát
- **Hely:** `crates/sliptoff-setup/src/ops.rs:596-633` (`install`), `crates/sliptoff-setup/src/ui.rs:559-569`, `main.rs:54` (`--dir`)
- **Bizonyíték:** Telepítéskor ha `o.dir` létezik, a telepítő átnevezi `<név>.old`-ra, majd `remove_dir_all(&old)`-dal törli. A „Tallózás” gomb mindig hozzáfűzi a `SlipTöff` almappát, a szövegmező és a `--dir` kapcsoló viszont ellenőrzés nélkül bármilyen abszolút útvonalat elfogad. Ha a felhasználó például `D:\Tools` vagy `C:\Users\x\Documents` útvonalat ír be, vagy így adja meg csendes telepítésnél, a telepítő **az egész meglévő mappát törli**. Ugyanez a kockázat áll fenn az eltávolításnál is: `delete_later` → `rmdir /s /q <dir>`.
- **Javaslat:** Csak üres vagy nem létező mappát fogadjon el, illetve olyat, amelyben már van egy korábbi SlipTöff-telepítés `install.json`-ja. Az `.old` csere csak ilyenkor történjen. A szövegmezőnél is legyen `SlipTöff` almappa, vagy figyelmeztetés.

### M3 – Az emelt jogú telepítő DLL-becsempészéssel támadható
- **Hely:** `crates/sliptoff-setup` (build, manifest), `assets/winres.rs`
- **Bizonyíték:** A `SlipTöff_Setup.exe` importjai között vannak nem KnownDLL könyvtárak: `dwmapi.dll`, `uxtheme.dll`, `opengl32.dll`, `dxgi.dll`, `uiautomationcore.dll`. A kódban sehol nincs `SetDefaultDllDirectories`, és a linker sem kap `/DEPENDENTLOADFLAG` kapcsolót. Gépszintű telepítésnél a setup `runas`-szal újraindítja magát. Ha a Letöltések mappában egy ilyen nevű DLL van, az rendszergazdai jogon töltődik be (CWE-427).
- **Javaslat:** Kapjon a linker `-C link-arg=/DEPENDENTLOADFLAG:0x800` kapcsolót, és a `main` első soraként fusson `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`. A GUI-függő DLL-eket érdemes késleltetve betölteni (`/DELAYLOAD`), hogy a beállítás még előttük érvényesüljön.

---

## KÖZEPES

### K-1 – A videóba kiírt billentyűk elárulják az AltGr-rel gépelt jelszókaraktereket
- **Hely:** `crates/sliptoff-video/src/keys.rs:61-75`
- **Bizonyíték:** Az AltGr a Ctrl és az Alt egyszerre lenyomott állapotaként érkezik. Magyar kiosztáson az AltGr+V (`@`) „Ctrl+Alt+V”-ként jelenik meg a videóban, ugyanígy az `\ | [ ] { } # & ;` karakterek. A lépésrögzítő ezt az esetet kezeli (`altgr`), a videós hook nem. A kapcsoló alapból ki van kapcsolva, de bekapcsolva jelszógépeléskor kiszivárogtatja a jelszó szerkezetét.
- **Javaslat:** Ha a `ToUnicodeEx` nyomtatható karaktert ad Ctrl+Alt mellett, a billentyűt hagyja ki, ahogy a `recorder.rs` is teszi.

### K-2 – Gépszintű telepítés egyéni mappába: a jogosultságot a szülőmappától örökli
- **Hely:** `ops.rs:596-633`
- **Bizonyíték:** Gépszintű telepítésnél nincs ACL-beállítás. Ha a mappa nem a Program Files alatt van (például `C:\SlipTöff`), akkor a `C:\` alapértelmezett ACL-jét örökli, amely az Authenticated Users csoportnak módosítási jogot ad az almappákra. Így bármely felhasználó lecserélheti az összes felhasználó által indított exe-t.
- **Javaslat:** Gépszintű módban csak a Program Files alá engedjen telepíteni, vagy állítson be explicit ACL-t: Administrators/SYSTEM teljes jog, Users olvasás és futtatás.

### K-3 – Virtuális nyomtató: gépszintű nyomtató egyetlen felhasználó profiljába mutató porttal
- **Hely:** `ops.rs:500-520`, `crates/sliptoff-app/src/app/send.rs:62-104`
- **Bizonyíték:** A „SlipTöff Printer” gépszintű, a portja viszont egy fájl a telepítő felhasználó `%LOCALAPPDATA%\SlipToeff\PrintInbox\print.pdf` útvonalán. Ebből két gond adódik. Egyrészt a többi felhasználó nyomtatása is ebbe a postaládába kerül, ami adatszivárgás a felhasználók között. Másrészt ha a UAC-engedélyt egy másik rendszergazdai fiók adja meg, a `LOCALAPPDATA` az övé lesz, és a nyomtató a felhasználónak nem működik. Azt is ellenőrizni kell, hogy a spooler a fájlportot a felhasználó nevében vagy SYSTEM-ként írja: a felhasználó által írható célnál a junction- és symlink-trükkök ismert kockázatot jelentenek (PrintDemon-osztály).
- **Javaslat:** Felhasználónkénti port, vagy a postaláda a `%ProgramData%` alatt felhasználónkénti, szűkített ACL-lel. Teszt több felhasználóval.

### K-4 – Aláírókulcs és jelszó egymás mellett, nyílt szövegben
- **Hely:** `.signing\sliptoff-sign.pfx` + `.signing\pass.txt`, `scripts/new-signing-cert.ps1`, `scripts/build-release.ps1:13-26`
- **Bizonyíték:**
  - A PFX mellett ott van a jelszava nyílt szövegben.
  - A kulcs exportálható, és a `CurrentUser\My` tárolóban is benne van (`HasPrivateKey = True`).
  - A `signtool /p <jelszó>` parancssorban adja át a jelszót, ami a folyamatlistában látszik.
  - Ha nem éri el az időbélyeg-szervert, csendben időbélyeg nélkül ír alá.
  - Az `uninstall.exe` aláíratlan: az `exe_part` levágja a tanúsítványtáblát.
  - Az önaláírt tanúsítvány miatt a SmartScreen és a `Get-AuthenticodeSignature` eredménye `UnknownError`.
- **Javaslat:**
  - Az aláírás a tárolóból menjen (`signtool /sha1 <thumbprint>`), nem exportálható kulccsal. A PFX-et és a `pass.txt`-t törölni kell, vagy DPAPI-val védeni.
  - Időbélyeg nélkül a build álljon le (vagy legyen erre kapcsoló).
  - Az `uninstall.exe` külön aláírva kerüljön be: írja alá a build, és a csomag ne a setupból vágja ki.
  - Nyilvános terjesztéshez tanúsítványhatóságtól (CA) vagy Azure Trusted Signingtól származó tanúsítvány kell.

### K-5 – „Mind kapcsolható”: 3 funkciónak nincs kapcsolója, 2 csak részben kapcsolható
- **Hely:** `crates/sliptoff-config/src/lib.rs:338-395`, `crates/sliptoff-app/src/app.rs:3945-3961`
- **Bizonyíték:** A 20 funkcióhoz 15 kapcsoló és 2 sablonmező tartozik.
  - Nincs kapcsoló: **#7** (toll, radír, ívelt nyíl, betű/római számozás), **#15** (lépés elvetése felvétel közben), **#17** (begépelt szöveg lépésként; biztonsági szempontból ez a legfontosabb, lásd M1).
  - Részben kapcsolható: **#1** (az Explorer „Szerkesztés SlipTöff-fel” menüpontja a telepítő „társítások” opciójához kötött, az `open_clipboard` kapcsoló nem hat rá) és **#4** (az OCR → vágólap profilszintű opció, Funkciók-kapcsolója nincs).
  - Egyéb: a `step_zoom` bekapcsolva csendben felülírja a „csak az ablak” kivágási beállítást (`steps_page.rs:316-322`).
- **Bizonyíték a fordításra:** mind a 15 kapcsoló címe és leírása megvan HU/EN/DE nyelven, ez rendben van.
- **Javaslat:** Kapjanak kapcsolót a #7, #15 és #17 funkciók. A #1 kapcsolója a futó alkalmazásból is kezelje az Explorer-menüpontot (HKCU), a #4 pedig kerüljön a Funkciók közé. A STATUS és a funkciómátrix szövegét is javítani kell.

### K-6 – A pánikok naplója elveszhet
- **Hely:** `Cargo.toml` (`panic = "abort"`), `crates/sliptoff-app/src/shell.rs:259-281`
- **Bizonyíték:** A pánikkezelő a `tracing_appender::non_blocking` sorába ír. Az `abort` miatt a folyamat azonnal leáll, mielőtt a háttérszál kiírná a sort, így az összeomlás oka nagy eséllyel nem kerül a naplóba.
- **Javaslat:** A pánikkezelő szinkron módon írjon egy `crash.log` fájlba (`OpenOptions::append` + `flush`), vagy release-ben `panic = "unwind"` legyen. Egy minidump is hasznos lehet.

### K-7 – Memória: tálcán 133 MB, és a könyvtár-bélyegképek gyorsítótára korlátlan
- **Hely:** `crates/sliptoff-app/src/app/library_page.rs:58-99`, `app.rs:160`, `app.rs:1507`
- **Bizonyíték:**
  - Mérve: rejtett ablakkal is 133 MB privát memória (a GL-kontextus és az egui él). A projektmemória szerint M0-ban 71 MB volt.
  - A `lib_tex` HashMap-ből soha nem törlődik semmi: görgetéskor minden 320 px-es bélyegkép RGBA-textúraként bent marad (~300 KB/kép, 2000 elemnél ~600 MB).
  - A JPEG-dekódolás és a 2000 soros, BLOB-os FTS-lekérdezés a UI-szálon fut.
  - A rögzítés utáni QR-keresés (`qr::scan`) szintén a UI-szálon fut, 4K képen akadást okozhat.
- **Javaslat:**
  - LRU a látható elemek körül (például 300 textúra).
  - A bélyegképek dekódolása és a keresés menjen a `libworker` szálra, a lista lekérdezése BLOB nélkül, a kép igény szerint töltődjön.
  - A QR-keresés is háttérszálon fusson.
  - Tálcán állva érdemes megszüntetni a renderert, vagy könnyű (renderer nélküli) tálcás folyamatot használni.

### K-8 – Nem megbízható fájlok megnyitása erőforráskorlát nélkül
- **Hely:** `crates/sliptoff-doc/src/project.rs:88-143`, `crates/sliptoff-steps/src/lib.rs:326-328`
- **Bizonyíték:** A `.sliptoff`, `.slipguide` és `.snagx` ZIP-bejegyzéseit a program `read_to_end`-del, korlát nélkül olvassa be. A fájltípusok társítva vannak, így dupla kattintás egy ZIP-bombára memóriakimerüléshez vezet (`abort`).
- **Javaslat:** A bejegyzésméret legyen korlátozva (`f.size()` ellenőrzése, `take(limit)`), és a képdekódolásnál `image::Limits` legyen beállítva.

### K-9 – Többes megnyitás („Szerkesztés SlipTöff-fel” több képen): csak az utolsó kép nyílik meg
- **Hely:** `crates/sliptoff-app/src/shell.rs:98-126`
- **Bizonyíték:** A második példány egyetlen fájlba (`open_request_file`) írja a megnyitandó útvonalat, majd jelez. Ha az Explorer egyszerre N folyamatot indít, ezek felülírják egymás kérését. Emellett a `Local\SlipToeff.Instance` mutexet bármely, ugyanabban a munkamenetben futó folyamat előre lefoglalhatja, és akkor a SlipTöff nem indul el.
- **Javaslat:** A kérések egyedi nevű fájlokba (sorba) kerüljenek, vagy `WM_COPYDATA`, illetve named pipe útján jussanak el. A mutex nevében legyen a felhasználó SID-je.

---

## ALACSONY

| # | Megállapítás | Hely / bizonyíték | Javaslat |
|---|---|---|---|
| A-1 | A kiadott exe-ben 1200-nál több helyen szerepel `C:\Users\<user>\.cargo\registry\…` (felhasználónév, és gépfüggő, nem reprodukálható build) | `dist\1.2.0\SlipTöff.exe` | `--remap-path-prefix` vagy `-Z trim-paths` / `[profile] trim-paths` |
| A-2 | A portable ZIP nem reprodukálható: a `Compress-Archive` eltárolja a fájlok módosítási idejét, a mátrix viszont „rögzített ZIP-időbélyeget” állít | `scripts/build-release.ps1:75` | ZIP írása a `payload::pack`-hez hasonló, rögzített időbélyegű kóddal |
| A-3 | Az eltávolító az ideiglenes másolatát kiszámítható néven teszi a `%TEMP%`-be, és onnan emelt jogon futtatja (TOCTOU ugyanazon felhasználó alacsonyabb integritású folyamatai felől) | `crates/sliptoff-setup/src/main.rs:267-280` | Saját, szűkített ACL-ű alkönyvtár, véletlen névvel |
| A-4 | A titkos mező szövege is a memóriában gyűlik (`t.text.push_str`), és nem nullázódik | `recorder.rs:593` | Titkos mezőnél csak a karakterszámot tárolja |
| A-5 | A címkeszűrő `LIKE` mintájában a `%` és a `_` nincs escape-elve; a fenntartott fájlnevek (`CON`, `NUL`) és a záró pont nincs kezelve a névsablonban | `crates/sliptoff-library/src/lib.rs:298`, `crates/sliptoff-config/src/lib.rs:399-446` | `ESCAPE '\'`; fenntartott nevek elé `_` |
| A-6 | A Markdown-export nem escape-eli a UIA-elemneveket és a leírásokat (nyers HTML kerülhet a MD-be) | `crates/sliptoff-steps/src/export.rs` (MD ág) | `<` `>` és a MD-vezérlőkarakterek escape-elése |
| A-7 | A tesztkampók (`SLIPTOFF_AUTOCAPTURE`, `_DEMO`, `_GUIDE_EXPORT`, `_LOG` …) a release binárisban is aktívak | `app.rs`, `rg SLIPTOFF_` (22 változó) | Saját `cfg` feature alá kerüljenek, vagy csak portable módban működjenek |

---

## Kódminőség és architektúra

- **Jó:** 13 crate, világos felelősségi körökkel (capture, doc, editor, video, steps, share, setup). Clippy és fmt tiszta. 112 `unsafe` blokk, mindegyiknél SAFETY-megjegyzés. A nem teszt kódban csak ~25 `unwrap`/`expect` van, többségük `Mutex::lock().expect` vagy invariáns. A hibák szöveges `Result`-ként jutnak a UI-ig, a hibákat toast jelzi. A ZIP-kibontás `enclosed_name`-mel védett a path traversal ellen. Az SQL paraméterezett. A HTML/DOCX/PPTX-export escape-el.
- **Gyenge:**
  - `crates/sliptoff-app/src/app.rs` 5203 soros, az `App` struktúrának ~110 mezője van („god object”).
  - Az `sliptoff-app` crate kb. 10 000 sor UI-logika, **0 unit teszttel**.
  - A hibák jelentős része lenyelődik (`let _ =`, `.ok()`). Például a hotkeys, shell és send moduloknál ~100 helyen.
  - A hibák `String`-ek, nincs típusos hibaenum, így a hívó nem tud ágat választani (ez alól csak a setup `Failure` kivétel).
- **Javaslat:** Az `App` legyen oldalankénti állapot-struktúrákra bontva (a `library_page.rs`, `video_page.rs` és `steps_page.rs` már elindult ebbe az irányba). A tiszta logika (név- és útvonal-kezelés, after-capture döntések, feature-kapuk) kerüljön tesztelhető függvényekbe.

## Tesztlefedettség (a 20 új funkció)

- **Automatikus teszt fedi:**
  - füstteszt: #1, #4 (tűzés), #5, #8, #18, #19, #20;
  - unit teszt: #6 (QR), #14 (billentyűcímkék), #17 (jelszó üres);
  - élő teszt: #9 (HDR), #13 (crash-safe).
- **Nincs rá automatikus teszt:** #2 (az átlátszóság és a nagyítás), #3 (gyorspanel), #7 (toll, radír, ívelt nyíl, számozás), #10 (szépítés), #11 (a teszt `ignored`, mert az asztalt módosítja), #12 (vonalzó), #15 (lépés elvetése), #16 (lépés-zoom).
- **Hiányzó biztonsági tesztek:** UIA-hiba esetén a titkosság (M1), fókuszváltás gépelés közben, AltGr a videós hookban (K-1), a telepítő meglévő mappára (M2).

## Dokumentáció-eltérések

- `README.md`: „Állapot: 1.0.0” (valójában 1.2.0).
- `docs/03-funkciomatrix.md` 7. szakasz: a PDF, MP4, HEIF, Snagx és drag-and-drop sorai még `○ / ◐` állapotúak, miközben a 3. szakasz ugyanezeket ✅-nak mondja. A 8. szakasz szerint az aláírás „◐ (tanúsítvány nélkül nem futtatva)”, holott az 1.2.0 alá van írva.
- `STATUS.md` és a funkciómátrix 9. szakasza: „Mind kapcsolható”. Ez nem igaz, lásd K-5.
- A „Nincs hálózati kód” állítás igaz: nincs HTTP crate. A `tokio` ugyan szerepel a `Cargo.lock`-ban, de a Windows-buildbe nem kerül be. Hálózati forgalmat csak a QR-link megnyitása okoz, felhasználói kattintásra.

## Projektszabályok megfelelése

| Szabály | Eredmény |
|---|---|
| Nincs Electron | ✅ eframe/egui (Glow, wgpu-tartalékkal) |
| Nincs generatív AI | ✅ OCR: Windows.Media.Ocr; redakció, háttér, smart move: klasszikus algoritmusok |
| Offline, telemetria nélkül | ✅ a futtatott kódban nincs hálózati hívás (a build egy RFC 3161 időbélyeg-szervert ér el) |
| Ingyenes/OSS függőségek | ✅ `scripts/licenses.ps1` engedélylista (MIT, Apache, BSD, ISC, Zlib, MPL-2.0 …) |

## Javasolt sorrend

1. **K1 + M1** (adatvédelem). Ezek a legkisebb munkával a legnagyobb kockázatot szüntetik meg: a videónál csak kattintás naplózódjon, fail-closed jelszóvédelem kell, és kapcsolók.
2. **M2 + M3** (telepítő). A mappaellenőrzés és a DLL-betöltés szigorítása egyenként néhány sor.
3. **K-5** (hiányzó kapcsolók), **K-1** (AltGr), **K-4** (aláírókulcs).
4. **K-6 – K-9** (stabilitás és teljesítmény), majd az alacsony súlyosságú tételek és a dokumentáció.
