# SlipTöff 1.3.5 – független ellenőrzés

Dátum: 2026-12-05 · Alap: `AUDIT-1.3.4-teljes.md` · Vizsgálva: a forrás és a `dist\1.3.5` · A forráskódon nem módosítottam.

## Eredmény röviden

A kiadás rendben van.
- **Az `app.rs` szétbontása nem változtat a működésen.** Függvényenként összevetettem a 1.3.4-es forrással: mind a 215 függvény megvan. Csak az 5 szándékosan módosított függvény tér el, ezek a tálcás memóriához és a kérésfeldolgozáshoz tartoznak.
- **A tálcás memóriafelszabadítás nem rontja el a visszaállítást.** Élőben két tálca-ciklust futtattam nyitott képpel: a működő memória 126 MB-ról 7 MB-ra esett, és visszaállításkor a kép újratöltődött.
- **Az F1–F4 patch változatlanul bekerült, az F5 és az F6 javítva van.**

**Egy új, alacsony súlyosságú hibát találtam az F5 javításában:** a régi telepítések eltávolításakor a fájllista követi a `docs\` és az `i18n\` mappában lévő junctiont (könyvtárcsatolást), így a csatolt mappa fájljai is törlődnének. Ezt teszttel reprodukáltam, és kész javítás van rá: **`audit-patches/audit-1.3.5-junction.patch`**.

## Amit futtattam

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test --workspace --release --locked` | 117 PASS, 0 FAIL, 12 ignored |
| `cargo clippy … -D warnings` / `cargo fmt --check` | tiszta / tiszta |
| SHA256SUMS | egyezik (3/3) |
| Aláírás (exe, setup) | `5039…C865`, időbélyeggel; `UnknownError` (önaláírt) |
| `smoke-shell`, `smoke-viewer`, `smoke-features`, `smoke-recovery` a portable binárison | mind PASS; smoke-shell: 73 MB privát working set, 0,05 % üresjárati CPU |
| Az F1–F4 patch azonossága | `picture.rs` és `export.rs`: a sorvégeket nem számítva azonos az általam küldött változattal; `steps/src/lib.rs` bájtra azonos |
| Az `app.rs` szétbontása | függvényenkénti összevetés a 1.3.4-es forrással (lásd lent) |
| Tálca élő próbája | saját script, lásd lent |

## Az `app.rs` szétbontása

Egy scripttel kigyűjtöttem a 1.3.4-es és a 1.3.5-ös `sliptoff-app/src` összes függvénytörzsét a tesztmodulokon kívül. A kommenteket, a szóközöket, a `pub(super)` láthatóságot és a modulútvonal-előtagokat nem vettem figyelembe. Utána név szerint összevetettem a kettőt.

- 215 régi függvény, mind megvan; 5 új függvény (`tray_idle`, `trim_working_set`, `free_caches`, `parse_request`, `opens_in_viewer`).
- Csak 5 függvény törzse tér el, és mind szándékos:

| Függvény | Változás | Értékelés |
|---|---|---|
| `App::new` | két új mező: `tray_since`, `tray_trimmed` | ✅ |
| `ui` | rejtett ablaknál `tray_idle`, megjelenéskor a két mező nullázása | ✅ |
| `take_open_requests` → `parse_request` | a kérés értelmezése külön, tesztelhető függvénybe került, a logika soronként azonos | ✅ |
| `wants_viewer` → `opens_in_viewer` | külön függvény, ugyanaz a `match` | ✅ |
| `finish_capture` | csak formázás (vessző) | ✅ |

## Tálca: memória és visszaállítás

Élő próba a kiadott portable programmal, külön tesztpéldányban, saját naplóval:

| Lépés | Ablak | Memória | Napló |
|---|---|---|---|
| Indítás `pic1.png` paraméterrel | látszik | WS 126 MB, privát WS 76 MB, commit 148 MB | `viewer shown pic1.png` |
| WM_CLOSE, 7 s várakozás (tálca) | rejtett, a folyamat fut | **WS 7 MB**, privát WS 3 MB, commit 143 MB | `tray trimmed` |
| Újraindítás paraméter nélkül (visszaállítás) | látszik | WS 27 MB | **`viewer shown pic1.png`** (a kép újratöltődött) |
| `pic2.png` megnyitása a futó példányban | látszik | – | `viewer shown pic2.png` |
| Második ciklus: tálca, majd `pic1.png` megnyitása onnan | látszik | WS 29 MB | `tray trimmed`, `viewer shown pic1.png` |
| Üresjárat a visszaállítás után | – | 0,13 % CPU | – |

A visszaállítás mindkét ciklusban működött, a gyorsítótárak újratöltődtek.

Megjegyzés: a `SetProcessWorkingSetSize` a working setet csökkenti, a lefoglalt (commit) memória 143–148 MB marad. A fejlesztő „privát 119 MB” értékét ezzel a mérőszámmal nem kaptam vissza. A Windows memórianyomás alatt így is a tálcán futó programtól veszi el először a lapokat, tehát a hatás valós, de a lefoglalt memória nem csökken.

## Új megállapítás

### J1 – Alacsony: a régi telepítések eltávolítása követi a junctiont a `docs\` és az `i18n\` mappában
- **Hely:** `crates/sliptoff-setup/src/ops.rs`, `legacy_files` → `walk`: `if p.is_dir()`. Ez követi a junctiont és a szimbolikus linket.
- **Bizonyíték (teszt):** a telepítési mappában `docs\link` → `mklink /J` egy külső mappára, benne `precious.txt`. Az 1.3.5-ös `legacy_files` listájában ott van a `docs\link\precious.txt`. A `delete_later` ezt a fájlt a junctionön keresztül törölné, vagyis a csatolt külső mappából.
- **Elérhetőség:** csak a 1.2.1 előtti, fájllista nélküli telepítésnél, és csak ha valaki junctiont tett a program `docs\` vagy `i18n\` mappájába. Ez ritka, de ha előfordul, adatvesztéssel jár.
- **Ugyanez a minta:** a `keep_user_files` (frissítéskor) ugyanígy bejárná a junctiont, és a csatolt mappa fájljait áthelyezné az új telepítésbe.
- **Javítás (patch):** mindkét bejárás `symlink_metadata`-t használ, és kihagyja a `FILE_ATTRIBUTE_REPARSE_POINT` (0x400) bejegyzéseket. A `FileType::is_symlink` junctionre `false`-t ad, ezt a teszt is megmutatta. Új teszt: `legacy_list_does_not_follow_junctions`, `mklink /J`-vel, rendszergazdai jog nélkül. Közben a `delete_later` doc-kommentje visszakerült a helyére, mert a 1.3.5-ben a `legacy_files` fölé csúszott.
- **A patch ellenőrzése egy másolaton:** a `sliptoff-setup` 10/10 tesztje zöld, a clippy és az fmt tiszta, a `git apply --check` a jelenlegi forrásra hiba nélkül lefut.

## A 1.3.5 állításai

| Állítás | Ellenőrzés | Állapot |
|---|---|---|
| F1–F4 patch változatlanul | lásd fent | ✅ |
| F5: a régi telepítésnél csak ismert fájlok törlődnek, rekurzív `rmdir` nélkül | `delete_later`: üres lista esetén `legacy_files`, csak `rmdir /q` | ✅, kivéve J1 |
| F6: STATUS.md | javítva | ✅ |
| Az app.rs szétbontása tiszta áthelyezés | 215/215 függvény, csak 5 szándékos eltérés | ✅ |
| Tálca: gyorsítótár elengedése és working set csökkentése 3 s után | élőben 126 → 7 MB WS, visszaállítás rendben | ✅ (a commit memória nem csökken) |

## Javaslat
1. Az `audit-patches/audit-1.3.5-junction.patch` beolvasztása.
2. Ezen kívül nincs nyitott tétel. A gépszintű telepítés és a nyomtató élő próbája (`scripts\test-admin.ps1`) továbbra is Andorra vár.
