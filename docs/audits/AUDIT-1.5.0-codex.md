# SlipTöff 1.5.0: független ellenőrzés és a Codex-megállapítások javítása

Dátum: 2026-12-05
Alap: `dist\1.5.0` és az 1.5.0-s forrás, valamint a `CODEX-REVIEW.md`
Javítócsomag: **`audit-patches/audit-1.5.0-codex.patch`**
A forráskódon nem módosítottam. Minden javítás egy másolaton készült és ott is lett tesztelve.

## Eredmény röviden

- **Az 1.5.0 rendben van.** Az új funkciók működnek, mind a 11 füstteszt átment a kiadott, aláírt binárison.
- **A Codex mind a 14 megállapítását ellenőriztem a forráson, és mind valós.** Kettő súlyosabb, mint ahogy a Codex leírta:
  - **MP4-export:** ha a célfájl a projekt egyik forrásklipje, az export először ezt a klipet törli, utána próbálja beolvasni. Ilyenkor az eredeti és az export is elvész.
  - **Telepítő:** az 1.2.1 előtti telepítésekből egyáltalán nem költözik át semmi, és a régi mappa teljes egészében törlődik a felhasználó fájljaival együtt.
- **Mind a 14 hibára kész a javítás, egyetlen patch-ben**, 11 új regressziós teszttel.
  - A patch az 1.5.0-s fára a `git apply --check` szerint hiba nélkül alkalmazható.
  - A patch-elt fán a teljes teszt **129 PASS, 0 FAIL, 12 ignored**; a clippy (`-D warnings`) és a `cargo fmt --check` tiszta.
  - Az új függőség: nincs. Az új Windows-import (DLL): nincs.

## Az 1.5.0 ellenőrzése

| Ellenőrzés | Eredmény |
|---|---|
| SHA256SUMS | egyezik (3/3) |
| Aláírás (exe, setup) | `5039…C865`, időbélyeggel; `UnknownError` (önaláírt), mint eddig |
| 11 füstteszt a kiadott portable binárison (az új smoke-guarddal, valódi portable mappa mellett) | mind PASS. A mappában lévő felhasználói fájl és a `portable.flag` megmaradt, ideiglenes másolat nem maradt utánuk. |
| #2 átkattintható tűzés | smoke-features: a tűzött kép közepére kattintva a kattintás az alatta lévő ablakhoz jut. A kódban a Ctrl+Shift visszafogás és a narancs keret rendben van. |
| #5 HSL | a `format_color` képlete helyes, a 360°-os átfordulást (`% 360`) is kezeli; 5 egységteszt |
| #12 vonalzó az overlay-en (M) | smoke-capture: elvárt 625 px, Δx 375, Δy 500; mért ugyanennyi |
| #11 értesítés-emlékeztető | `SHQueryUserNotificationState` + `ms-settings:notifications`. Ez a támogatott út, a döntés indoklása helyes. |
| Gyors újraindítás (`acquire_instance`) | kódban átnézve: a mutexet `WAIT_OBJECT_0` vagy `WAIT_ABANDONED` esetén veszi át. A kérésfájlt törli, legfeljebb 3 s-ig vár, és ha nem veszi át, a handle-t lezárja. Hibát nem találtam. Élő versenyteszt nem volt. |
| A Codex által jelzett fmt-hibák (app.rs, pins.rs, settings_page.rs) | az 1.5.0-ban már nincsenek |

## A Codex-megállapítások és a javítások

Minden javítás a meglévő crate-eken belül van, az eddigi működés változatlan. A „Teszt” oszlopban az új teszt neve szerepel. Ezek a tesztek a régi kódon elbuknak, vagy (az MP4-parsernél) összeomlanak.

### P1 – magas prioritás

| # | Ellenőrzés | Javítás | Teszt |
|---|---|---|---|
| 1 Videó-helyreállítás | **Valós.** A `concat` átugorja a megnyithatatlan részt, olvasási hibánál abbahagyja a részt, és mégis sikert ad. Ezután a `finish_parts` minden részt töröl. | A `concat` visszaadja a nem teljesen átmásolt részeket. Ezek nem törlődnek, hanem `név.partNNN.kept.mp4` néven megmaradnak, és a helyreállítás nem kínálja fel őket újra. A felület ilyenkor szól (`video-recover-kept`, hu/en/de). Az újrakódoló tartalékág ugyanígy működik. | `partial_join_keeps_the_part_it_could_not_read` (2 jó és 1 sérült rész) |
| 2 Telepítő-frissítés | **Valós, és rosszabb a leírtnál.** Névütközéskor a felhasználó fájlja kimarad, a hibákat a kód elnyeli, a régi mappát pedig rekurzívan törli. 1.2.1 előtti telepítésnél (nincs fájllista) semmit nem költöztet, mégis töröl. | A `keep_user_files` jelzi, ha valamit nem tudott átvinni (ütközés, olvasási vagy áthelyezési hiba). Ilyenkor a régi mappa megmarad, és az elérési útja a naplóba kerül. Fájllista nélkül a régi telepítések ismert fájllistáját használja (`legacy_files`). A junctiont nem követi, hanem egészében viszi át. | `user_files_survive_a_name_clash_on_update` |
| 3 Autosave | **Valós.** Két friss dokumentum, illetve visszavonás utáni új szerkesztés ugyanazt a `(hossz, kurzor)` jelet adja. A dokumentumot már írás előtt mentettnek jelöli. A háttérmentések párhuzamosan futhattak. A kilépéskori törlés után egy még futó mentés újra létrehozhatta a fájlt. | A dokumentum `revision` számot kap: minden szerkesztés, visszavonás és új dokumentum új számot ad. A jel a revízió és az effektek együtt, így a csak effektet érintő változás is mentődik. Egyszerre egy mentés fut, és csak a sikeres mentés számít mentettnek, a sikertelent a program újrapróbálja. A `clear_recovery` megvárja a futó mentést. | `revision_tells_documents_and_edits_apart`; smoke-recovery PASS |
| 4 MP4-parser összeomlás | **Valós.** Rövid `mvhd` vagy egy túlcsorduló 64 bites dobozméret pánikot okoz, ami `panic=abort` miatt az egész programot leállítja. | Minden határ ellenőrzött (`get`, `checked_add`, `try_from`). A nulla időalap nem ad időtartamot. | `damaged_headers_do_not_panic` (egy érvényes fájl minden csonkítása, rövid v1 fejléc, nulla időalap, kétféle túlcsordulás) |
| 5 Nyomtatás 50 oldal felett | **Valós.** Az 51. oldaltól a lapok elvesznek, a teljes PDF törlődik, és a program sikert jelez. | Oldalanként renderel és ment (`render_each`), így egyszerre egy oldal van a memóriában; korábban akár 50 dekódolt oldal, kb. 700 MB. Ha a feladat hosszabb a korlátnál, a teljes PDF `SlipTöff_print_<idő>.pdf` néven a képek mellé kerül, és a felület ezt megírja (`print-truncated`, hu/en/de). A korlát 50 oldal maradt. | `print_job_over_the_limit_is_kept_whole` (4 oldal, korlát 3); smoke-print PASS |
| 6 MP4-export felülírás | **Valós, és rosszabb a leírtnál.** A `Mp4Writer::create` azonnal törli a célt. Sikertelen exportnál a régi fájl elvész. Ha a cél maga a forrásklip, a klip a beolvasás előtt törlődik. | Az export `név.writing-<pid>-<idő>.mp4` fájlba készül, és csak a sikeres `finish()` után kerül a cél helyére. Hiba esetén az ideiglenes fájl törlődik, a cél érintetlen marad. Ha a csere nem sikerül (a célfájl nyitva van), a kész export megmarad, és a hibaüzenet megmondja, hol. Ez minden exportra érvényes: szerkesztő, képekből videó, helyreállítás. | `failed_export_keeps_the_old_file_and_source_can_be_the_target` |
| 7 smoke-guard | **Valós** (az én S1-javításom gyengéje). | A tesztek már nem a megadott exe mappájában futnak. A `New-SmokeCopy` a `%TEMP%\sliptoff-smoke-<guid>` mappába másolja az exe-t (és ha van, az `i18n` és `docs` mappát), minden futás ott dolgozik, a `Remove-SmokeCopy` pedig csak ezt a mappát törli. A jelölőfájl és a `SLIPTOFF_SMOKE_FORCE` megszűnt, mert nincs rá szükség. | élőben: 11/11 PASS valódi portable mappa mellett, a felhasználói `Data` és a `portable.flag` érintetlen |

### P2 – közepes prioritás

| # | Ellenőrzés | Javítás | Mérés / teszt |
|---|---|---|---|
| 8 MP4 hossza | **Valós.** Minden dekódernyitás beolvassa a teljes fájlt. | A hosszt a Media Foundation adja (`MF_PD_DURATION`). A teljes beolvasás csak tartalék, ha ez hiányzik. | 215 MB-os MP4 megnyitása: **101 ms → 1,3 ms** (medián, 5 futás), csúcs-commit **219 MB → 4 MB**. Az új teszt összeveti a kettő eredményét. |
| 9 Zajszűrés memóriája | **Valós**, a 879 MiB pontos. | A spektrumot a program kockánként újraszámolja ahelyett, hogy mindet tárolná. Az eredmény bitre azonos, ezt teszt ellenőrzi a régi algoritmussal szemben. | 10 perc mono hang: csúcs-commit **1259 MB → 334 MB**, idő **0,89 s → 0,62 s** |
| 10 `prune_missing` | **Valós.** | Csak akkor töröl, ha a fájl „nem található”, és a meghajtója vagy megosztása elérhető. Leválasztott meghajtónál vagy hozzáférési hibánál a címkék, a kedvencjelölés és a gyűjtemények megmaradnak. | `prune_keeps_files_on_a_missing_drive` |
| 11 FTS-tranzakció | **Valós.** | Az `add`, a `set_title`, a `set_tags`, a `set_ocr` és a `remove` egy tranzakcióban fut. | `title_and_search_index_change_together` |
| 12 Webkamera COM-szivárgás | **Valós.** A `drop(a.clone())` nem enged el semmit, és az indításnál a korai hibaágak a tömböt is megtartják. | `free_activates`: minden elemet pontosan egyszer enged el, utána a tömböt. Mindkét helyen, minden ágon. | `device_enumeration_does_not_fail` (meglévő) |
| 13 Teljes fájl beolvasása dekódolás előtt | **Valós** (`open_image`, `.snagx`). | `decode_image_file`: a dekóder közvetlenül a fájlból olvas, ugyanazokkal a korlátokkal. A ZIP-olvasó `File`-t kap. | `snagx_zip_container_yields_largest_image` (meglévő) |
| 14 1000. résztől | **Valós.** A rendezés ráadásul szöveg szerinti volt, ezért a `part1000` a `part101` elé került volna. | Legalább 3 számjegyet fogad el, és számként rendez. | `parts_after_999_are_found_in_order` (998–1001) |

## Amit nem változtattam (tudatosan)

- **Telepítő:** ha a régi mappa megmarad, ezt csak a napló írja ki, a telepítő felülete nem. A felületi üzenethez az `install()` visszatérési értékét és a setup feliratait is módosítani kellene. Ha kell, kis munka.
- **Nyomtatás:** a korlát továbbra is 50 oldal. Ez termékdöntés; oldalanként renderelve a memória már nem indok rá.
- **Hangexport:** a teljes PCM továbbra is egyszerre gyűlik össze. A zajszűrés miatti 879 MB-os csúcs megszűnt, a maradék (10 percnél kb. 2 × 115 MB) blokkos íráshoz az A/V-szinkron miatt külön mérés kellene.
- **Képnézegető:** a `picture.rs` is beolvassa a teljes fájlt, mert az EXIF-hez és a veszteségmentes forgatáshoz bájtokra van szüksége. A Codex ezt nem jelezte, és nem is hiba.
- **cargo-audit:** nincs telepítve. A RustSec-ellenőrzés (mindkét lockfile) továbbra is nyitott; telepítéséhez letöltés kell.

## Javaslat

1. Az `audit-patches/audit-1.5.0-codex.patch` beolvasztása a fejlesztői szálban (Andor jóváhagyása után).
2. Az 1.5.0 kiadható. A gépszintű telepítés és a nyomtató élő próbája (`scripts\test-admin.ps1`) továbbra is Andorra vár.
