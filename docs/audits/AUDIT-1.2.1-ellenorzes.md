# SlipTöff 1.2.1 – az audit javításainak független ellenőrzése

Dátum: 2026-12-03 · Alap: `AUDIT-1.2.0.md` · Vizsgálva: a forrás és a `dist\1.2.1` · A forráskódon nem módosítottam.

## Eredmény röviden

A kritikus és a magas súlyosságú tételek **ténylegesen javítva vannak**. Ezt kódolvasással és élő próbával ellenőriztem.

Egy új, közepes súlyosságú hibát találtam. A telepítő a célmappa mellett lévő `<név>.old` és `<név>.new` mappát ellenőrzés nélkül törli, és ezt élőben reprodukáltam.

A K-7 (memória) és az A-7 (tesztkampók) csak részben javult. A kódminőségi javaslatok nem változtak, ezt a fejlesztési thread előre jelezte.

## Amit futtattam

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test --workspace --release --locked` | 107 PASS, 0 FAIL, 10 ignored |
| `cargo clippy … -D warnings` / `cargo fmt --check` | tiszta / tiszta |
| `smoke-features.ps1` a kiadott 1.2.1 portable binárison | 33/33 PASS |
| SHA256SUMS | egyezik |
| Aláírás: exe, setup, telepített `uninstall.exe` | mind aláírt, időbélyeggel; új tanúsítvány (`5039…C865`), a kulcs **nem exportálható** (ellenőrizve). A régi kulcs nincs a tárolóban, a `.pfx` és a `pass.txt` törölve. Státusz továbbra is `UnknownError`, mert önaláírt. |
| DLL-becsempészés: hamis `dwmapi`, `uxtheme`, `dxgi`, `opengl32`, `uiautomationcore`, `bcryptprimitives` DLL a setup mellett | a setup elindult, és mind a System32-ből töltődött. `DependentLoadFlags = 0x800` (az 1.2.0-ban 0x0); a GUI-DLL-ek késleltetve töltődnek. |
| Telepítő élő próba, tesztazonosítóval (`SLIPTOFF_SETUP_TEST=1`) | lásd az M2 sort |
| Helyi útvonalak a binárisban | nincs `C:\Users\…` és nincs `Projektek` útvonal. Az egyetlen „andor” találat a HLSL `and`/`or` kulcsszó. |
| Portable ZIP | minden fájl időbélyege rögzített (2026-01-01) |
| Memória, üresjárat | 146 MB privát (változatlan) |

## Tételenként

| # | Állítás | Ellenőrzés | Állapot |
|---|---|---|---|
| **K1** | Videó alatt nincs billentyűhook | `video_page.rs:144-152`: `keyboard: false`, `typed_text: false`; a hook csak `keyboard: true` esetén települ (`recorder.rs:823`). A napló kapcsolható (`click_log`). | ✅ javítva. Eltérés: a kattintásnapló alapból be van kapcsolva. Kattintáspozíciót, UIA-elemnevet és ablakcímet tartalmaz, gépelt szöveget nem. Az ablakcím lehet érzékeny (például egy e-mail tárgya). |
| **M1** | Fail-closed jelszóvédelem | `focused()`: UIA-hiba esetén titkos (`unwrap_or(true)`, illetve `(Element::default(), true)`). Titkos még a konzol vagy terminál (osztály és exe szerinti lista) és a jelszóra utaló mezőnév. A fókuszt minden karakternél újraellenőrzi; titkos mezőnél csak karakterszámot tárol. A `typed_text` kapcsoló megvan, a teszt (`secret_detection_is_fail_closed`, `typed_text_off_…`) PASS. | ✅ javítva. Megjegyzés: a „kennung” szó (németül azonosító, felhasználónév) is titkosnak számít. Ez biztonsági szempontból ártalmatlan, de a felhasználónév kimarad az útmutatóból. |
| **M2** | A telepítő nem töröl idegen mappát | Élőben ellenőrizve. **Létező, nem üres mappa** → 6-os kilépési kód, a fájl megmaradt. **Gépszintű, Program Files-on kívül** → 6-os kód, a mappa nem jött létre. **Frissítés** → a felhasználó saját fájlja megmaradt. **Eltávolítás** → a program törlődik, a felhasználó fájlja megmarad, és a HKCU-bejegyzés is eltűnik. | ⚠ részben, lásd **Ú1** |
| **M3** | DLL-betöltés szigorítása | Élő próba és a PE-fejléc is igazolja (lásd fent). | ✅ javítva |
| **K-1** | AltGr a videós billentyűkben | `keys.rs:79-115`: `altgr_char` → kihagyja | ✅ javítva (kód alapján) |
| **K-2** | Gépszintű telepítés csak a Program Files alá | `target_problem`, élő próbával is | ✅ javítva |
| **K-3** | Nyomtató csak a saját felhasználónak | SDDL a telepítő SID-jével (`ops.rs:574`, `send.rs:67`) | ◐ élőben nem futtattam (UAC kell hozzá). Kockázat: ha a UAC-ot egy másik rendszergazdai fiók hagyja jóvá, a SID és a `LOCALAPPDATA` az övé lesz, és a felhasználó nem tud nyomtatni. |
| **K-4** | Aláírókulcs | Lásd fent; `build-release.ps1`: `/sha1` a tárolóból, időbélyeg nélkül leáll | ✅ javítva |
| **K-5** | Kapcsolók: #7, #15, #17 (+ napló, #4, #1) | Mind az 5 új kapcsoló a Funkciók listában van, és a kódban ténylegesen kapuz (`drawing_enabled`, `discard_step`, `typed_text`, `click_log`, `after_capture`). A #1 Explorer-menüpontját HKCU `LegacyDisable` kezeli. A három nyelv kulcskészletét teszt ellenőrzi. | ✅ javítva |
| **K-6** | Pániknapló | `shell.rs:335-350`: szinkron `crash.log`, backtrace-szel | ✅ javítva |
| **K-7** | Memória | LRU (300), dekódolási keret (24/képkocka), BLOB nélküli keresés, QR háttérszálon (`app.rs:1556`) | ◐ részben: tálcán futva a memória változatlan |
| **K-8** | Fájlkorlátok | `read_entry`: legfeljebb 512 MB/bejegyzés, a deklarált méretben nem bízik meg; `image::Limits` max_alloc 2 GB | ◐ lásd **Ú2** |
| **K-9** | Többes megnyitás, SID a névben | Kérésenként egyedi fájl (`nanos-pid.txt`) | ✅ javítva (kód alapján). A SID más felhasználó ellen véd, ugyanannak a felhasználónak egy másik folyamata ellen nem; ez elfogadható. |
| **A-1** | Útvonalak a binárisban | `--remap-path-prefix` | ✅ |
| **A-2** | Reprodukálható portable ZIP | rögzített időbélyegek | ✅ |
| **A-3** | Véletlen nevű temp mappa | kód szerint igen | ✅ (kód alapján) |
| **A-4** | Titkos szöveg nincs a memóriában | `chars` számláló, a szöveg nem kerül tárolásra | ✅ |
| **A-5** | `LIKE ESCAPE`, fenntartott nevek | `library/lib.rs:308`, `config/lib.rs:457-471` | ✅ |
| **A-6** | Markdown escape | `md_esc` | ✅ |
| **A-7** | Tesztkampók | csak akkor hatnak, ha `SLIPTOFF_INSTANCE` is be van állítva (`main.rs:17`) | ◐ még mindig környezeti változón múlik, de egy véletlenül beállított változó már nem hat a normál példányra. Elfogadható. |
| Dokumentáció | README, mátrix, STATUS | README: 1.2.1. A mátrix 7. szakasza frissítve, a 9. szakasz pontosítva. A STATUS felsorolja a nyitott tételeket. | ✅ |
| Kódminőség | App szétbontása, unit tesztek az app crate-ben | nem változott | ○ nyitott (jelezték) |

## Új megállapítások

### Ú1 – Közepes: a telepítő törli a célmappa melletti `<név>.old` / `<név>.new` mappát
- **Hely:** `crates/sliptoff-setup/src/ops.rs` (`install`): `let _ = std::fs::remove_dir_all(&staging); let _ = std::fs::remove_dir_all(&old);`
- **Reprodukció (élőben, tesztazonosítóval):** `…\m2\Inst.old\backup.txt` mappát hoztam létre, majd `SlipTöff_Setup.exe --silent --dir …\m2\Inst` (új, nem létező mappa). A telepítés 0-s kóddal lefutott, és a `Inst.old` mappa a benne lévő fájllal együtt **törlődött**. A `target_problem` csak magát a célmappát vizsgálja, a testvérmappákat nem.
- **Javítás:** A staging és a régi mappa kapjon egyedi, véletlen nevet (például `<név>.new-<véletlen>`), vagy a telepítő álljon le, ha ilyen mappa már létezik és nem tőle származik.

### Ú2 – Alacsony: a ZIP-korlát bejegyzésenként 512 MB, összesítve nincs korlát
- **Hely:** `crates/sliptoff-doc/src/project.rs:86-116`, `crates/sliptoff-steps/src/lib.rs:331`
- **Leírás:** Egy több képet tartalmazó `.slipguide` minden bejegyzése egyenként 512 MB lehet, így a teljes memóriahasználat nincs korlátozva. A max_alloc képenként 2 GB.
- **Javítás:** Legyen fájlonkénti összesített keret (például 1 GB), és alacsonyabb bejegyzéskorlát (egy képernyőkép PNG-ben ritkán nagyobb 100 MB-nál).

## Javaslat

1. **Ú1** javítása, néhány sor; utána egy 1.2.2 kiadás.
2. A nyomtatót és a gépszintű telepítést élőben a `scripts\test-admin.ps1` futtatásával kell kipróbálni, ami UAC-engedélyt kér.
3. Az Ú2, a tálcás memória és a kódminőségi tételek ráérnek, külön munkaként.
