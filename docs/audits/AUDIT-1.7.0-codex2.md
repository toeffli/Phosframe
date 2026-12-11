# SlipTöff 1.7.0: a második Codex-review javításai, valamint az 1.6.0 és az 1.7.0 ellenőrzése

Dátum: 2026-12-05
Alap: a kiadott 1.7.0 forrása, a `CODEX-REVIEW-2.md` (27 megállapítás) és az első javítócsomag (`AUDIT-1.5.0-codex.md`)
Javítócsomag: **`audit-patches/audit-1.7.0-codex.patch`**, amely az 1.7.0-ra készült. Ez **mindkét korábbi patch helyére lép.** Az `audit-1.5.0-codex.patch` és a `WIP-audit-1.5.0-codex2.patch` alkalmazására már nincs szükség.
A forráskódot nem módosítottam. Minden javítás egy másolaton készült, és ott is teszteltem.

## Eredmény röviden

- **A kiadott 1.6.0 és 1.7.0 rendben van.** A SHA256SUMS mindkettőnél 3/3 egyezik. Az exe és a setup aláírása `5039…C865` időbélyeggel, ugyanaz, mint eddig. A portable ZIP tartalma teljes, a termékverzió 1.7.0.
- **A Codex 27 megállapításából 24-et javítottam a kódban, 3-nál tudatos döntést hoztam** (lent indoklással). Az első patch 4 hibáját, amelyet a Codex talált, szintén javítottam.
- **Az 1.7.0 új kódjában 2 apróságot találtam és javítottam:**
  - a kihúzott kép fájlneve egy projektfájlból jöhetett;
  - a sáv áttetszősége `nan` értéket is elfogadott.
- **Ellenőrzés a patch-elt 1.7.0-n:**

  | Ellenőrzés | Eredmény |
  |---|---|
  | `cargo test --workspace` | **143 PASS, 0 FAIL**, 12 ignored |
  | `cargo clippy --workspace --all-targets -- -D warnings` | tiszta |
  | `cargo fmt --check` | tiszta |
  | Füsttesztek a javított release-buildön | **11/11 PASS**, a teszt után nem maradt `sliptoff-smoke-*` mappa |

- A patch 45 fájlt érint (+1956/−331). Új függőség és új DLL-import nincs. A sorvégek (CRLF/LF) fájlonként megegyeznek az eredetivel.
- **A fejlesztői szál fája időközben továbbhaladt** (jump list, tálca-bélyegkép). Ehhez készült egy második változat is: `audit-patches/audit-1.7.0-codex-onto-wip.patch`. Ez a mostani munkafára alkalmazható, egyetlen kézi összefésüléssel a `main.rs`-ben, amely már benne van. Azon a fán a clippy csak a fejlesztői szál új `taskbar.rs`-ében jelez 3 `chunks_exact` figyelmeztetést. A `settings_page.rs`-ben 1 fmt-eltérés van. Mindkettő a szál folyamatban lévő munkájából ered, nem a patchből.

## A Codex megállapításai és a javítások

A „Teszt” oszlopban az új regressziós teszt szerepel.

### P1 – adatvesztés vagy összeomlás

| # | Javítás | Teszt |
|---|---|---|
| 1 Ismételt helyreállítás felülírja a kész videót | Ha a cél már létezik, a helyreállítás szabad nevet választ: `név (2).mp4`. Az összefűzés ideiglenes fájlba ír, és csak sikeres lezárás után nevezi át. | `partial_join_keeps_the_part_it_could_not_read`, második helyreállítással bővítve |
| 2 Sávonkénti teljesség | Egy rész csak akkor számít teljesnek, ha minden sávja átkerült, és a leképezés nem üres. Különben a rész megmarad (`.kept.mp4`). | `part_with_a_stream_the_output_lacks_is_kept` |
| 3 Az eltávolító kívülre lép | Az `inside()` csak normál relatív komponenseket fogad el, és reparse pointon álló szülőnél megáll. A `legacy_files` nem indul junction-gyökérből. | `uninstall_list_stays_inside_the_folder` (a `docs` maga junction) |
| 4 Régi telepítés saját `docs`-fájlja | Fájllista nélküli frissítésnél egy `docs`/`i18n` fájl csak akkor számít a telepítőének, ha az új csomagban is szerepel. | `legacy_update_keeps_the_users_docs_file` |
| 5 Webkamera keskeny régión | `clamp(32.min(fw), fw)` | `camera_over_a_narrow_region_does_not_panic` |
| 6 Effektusok a projektfájlból | `Effects::sanitized()` betöltéskor a szerkesztő tartományaira szűkít: kitöltés 0–400, sarok 0–80, keret 0–40, arány 0–2, nem véges érték esetén 0. | `effects_from_a_file_stay_in_the_editors_ranges` |
| 7 Objektumképek memóriája | A képobjektumok ugyanazokkal a dekódolási korlátokkal töltődnek be, mint minden más kép. Az alapkép és az összes képobjektum együtt legfeljebb 3 GiB dekódolt pixelt foglalhat. A méretet a PNG-fejlécből ellenőrzi a dekódolás előtt. | `pictures_of_a_project_share_one_limit` |
| 8 Kilépés videólezárás közben | Egy közös `exit()` kezeli a kilépést. Leállítja az aktív felvételt, és megvárja a folyamatban lévő lezárásokat. Ez az 1.6/1.7 sávjának kilépési útjaira is érvényes. | fordítás és smoke-recovery |
| 9 GIF-, kép- és HEIC-export felülírás | `write_replacing`: ideiglenes fájlba ír, és csak sikeres lezárás után cseréli le a célt. A HEIC hibaága eddig a *meglévő* célfájlt törölte; ez megszűnt. Képkocka-exportra is érvényes. | `failed_save_keeps_the_old_file`; a GIF-teszt hibás tartománnyal is ellenőrzi, hogy a régi GIF megmarad |
| 11 Junction mögötti könyvtárelem | Az `is_gone` a legmélyebb létező útvonalrészt keresi. Ha az egy junction vagy link, amelynek a célja eltűnt, vagy hozzáférési hiba van, a bejegyzés megmarad. | `prune_keeps_files_behind_a_broken_junction` |
| 12 smoke-video fix nevei | A minta, az export (új `SLIPTOFF_VIDEO_OUT`, csak teszthez) és mind a 10 füstteszt naplója a saját másolatmappába kerül, nem fix nevű `%TEMP%` fájlba. | élő futtatás |

### P2 – erőforrás, párhuzamosság és helyesség

| # | Javítás | Teszt |
|---|---|---|
| 13 Sikertelen hangindítás | Leállítja a már futó képernyőrögzítést, lezárja az írót, és törli az elkezdett fájlt. | fordítás (hardverfüggő) |
| 14 Mikrofon-időtúllépés | Időtúllépéskor stop-jelzést küld. A szál, ha már senki nem vár rá, elengedi a mikrofont. | fordítás (hardverfüggő) |
| 15 Kilépési sorrend | Lásd #8. A `quitting` alatt nem indul autosave. A telepítő kérésére történő kilépés megtartja a recoveryt. | smoke-recovery |
| 16 Kérésfájl és indulási rés | A kérés `.part` néven íródik, és lezárva nevezi át `.txt`-re. Az olvasó csak kész kérést vesz át, és csak sikeres olvasás után töröl. A jelzést a második példány a várakozás alatt újrapróbálja, így az esemény létrejötte előtti rés nem veszít kérést. | smoke-shell |
| 17 Újrakiosztott azonosító | Az OCR-írás és a prune-törlés feltétele `id` **és** útvonal. Az FTS csak módosított sornál változik. | `late_ocr_does_not_land_on_a_new_item_with_the_same_id` (igazolja, hogy az SQLite tényleg újra kiosztja az azonosítót) |
| 19 MP4-hossz tartalékág | `inspect_file`: csak a dobozfejléceket járja be, és csak a `moov` dobozt olvassa be (legfeljebb 256 MiB), a médiaadatot nem. | `file_inspection_matches_memory`; az exporttesztek minden valódi MF-kimeneten összevetik a két olvasót |
| 20 Félbemaradt nyomtatási munka | Induláskor egyszer felveszi a korábban átvett, be nem fejezett `job_<idő>.pdf` munkát. A képek neve a munka saját időbélyegéből képződik, így újrapróbáláskor ugyanazokat a fájlokat írja felül. | `unfinished_job_is_found_with_its_stamp`; smoke-print |
| 21 Részfájl-lezárási hiba | A lezáró szál visszaadja az eredményét. Ha egy rész nem zárult le vagy hiányzik, a leállítás nem jelez sikert. | fordítás |
| 22 Frissítés megszakadása | A regisztráció a régi mappa törlése előtt fut. Ha hibázik, a régi mappa megmarad, és ez a naplóba kerül. | setup-tesztek |
| 23 Méretszámítás junctionön át | A `dir_size` kihagyja a reparse pointokat. | setup-tesztek |
| 24 Kiterjesztéskulcs törlése | Csak a saját alapértelmezett értéket törli, majd csak az üres kulcsot távolítja el. | setup-tesztek |
| 25 EXCEPINFO BSTR-szivárgás | A három BSTR a hibaszöveg kiolvasása után minden ágon felszabadul. | fordítás |
| 26 Nem Unicode argumentum | Az alkalmazás `args_os`-t használ, és az útvonal `OsString` marad. A setup pánik helyett 87-es kóddal kilép, és naplóz. | fordítás |
| 27 `.ftl` felülírás mérete | Legfeljebb 1 MiB-ot olvas be. Ennél nagyobb fájlnál a beépített fordítást használja. | `oversized_override_is_not_read` |

### Tudatos döntések (kódváltoztatás nélkül)

- **#10 Mellékfájlok (`.srt`, `.chapters.txt`, `<név>_files\step-NN.png`).** Ezek az export részei: a felhasználó az MP4 vagy a Markdown felülírását már jóváhagyta a mentési párbeszédben, és az ugyanolyan nevű mellékfájlok ugyanahhoz a kimenethez tartoznak. Más programok (OBS, Snagit) is így működnek. Külön kérdés kis haszonnal több párbeszédet jelentene. Ha mégis kell, a teljes kimeneti készlet ütközés-ellenőrzése kis munka.
- **#18 COM- és MF-párosítás.** A munkaszálak a `CoInitializeEx`-et és az `MFStartup`-ot a folyamat élettartamára hívják. A hiányzó `CoUninitialize` és `MFShutdown` csak egy referenciaszámlálót hagy nyitva, és ismétlődő hívásnál sem foglal újabb erőforrást. A javítás minden MF-úton szálszintű őrt igényelne, és ennek regressziós kockázata nagyobb a hasznánál. Ha egy profilozás szivárgást mutat, érdemes visszatérni rá.
- **#22 Félbemaradt csere felismerése a következő indításkor.** A régi mappa a regisztráció sikeréig megmarad, a hibát a napló rögzíti. A következő indításkori automatikus felismeréshez a setup felületét is módosítani kellene. Ezt elhalasztottam.

## Az 1.6.0 és az 1.7.0 új kódja

| Terület | Eredmény |
|---|---|
| Kompakt sáv kilépési útjai (1.6) | A sáv stop gombja a közös `stop_recording` úton fut, a tálcás kilépés a közös `exit()`-en. Az összefésülés után nincs olyan kilépési út, amely megkerülné a lezárás megvárását. |
| Sávprofilok (1.7) | A `normalise` üres listát nem enged, az aktív indexet a lista hosszára szűkíti. A demóban a `% profiles.len()` ezért nem oszt nullával. |
| Bélyegkép a sávon (1.7) | A méretszámítás 32768 px-es képnél sem csordul túl, nagyon magas képnél 16 px szélességre áll. |
| Teljes képernyős elrejtés (1.7) | `SHQueryUserNotificationState`, felvétel közben kikapcsol. Élőben nem próbáltam (a koordinátor szerint még nincs élőben tesztelve). |
| **Új javítás: kihúzott kép neve** | A szerkesztő a dokumentum címével nevezte el a `%TEMP%\SlipToeff\drag` alá írt PNG-t. A cím egy megnyitott `.sliptoff` fájlból is jöhet, és egy `..\..\` kezdetű cím húzáskor a mappán kívül egy meglévő `.png`-t írhatott felül. Az új `drag_path` egyetlen biztonságos fájlnévvé alakítja a címet, és törli az egy óránál régebbi húzásmásolatokat. Eddig ezek soha nem törlődtek. Mindhárom helyen ezt használja: szerkesztő, tűzött kép, sáv. Teszt: `dragged_names_stay_in_the_drag_folder`. |
| **Új javítás: `idle_opacity = nan`** | A TOML elfogadja a `nan` értéket, a `clamp` pedig megtartja. Ezért nem véges értéknél az alapértelmezett 0,45-öt használja. |

## Amit nem tudtam ellenőrizni

- A hardverfüggő utakat (hangeszköz-hiba, mikrofon-időtúllépés, webkamera) csak fordítással és kódúton követtem végig.
- Az 1.7.0 halványítását, teljes képernyős elrejtését és a sávból kihúzást élőben nem próbáltam.
- A gépszintű telepítés és a nyomtató élő próbája (`scripts\test-admin.ps1`) továbbra is Andorra vár.

## Javaslat

1. Az `audit-1.7.0-codex.patch` beolvasztása a fejlesztői szálban, Andor jóváhagyása után. Ha a fa már továbbhaladt, az `-onto-wip` változatot kell használni.
2. A két korábbi patch törölhető vagy archiválható.
