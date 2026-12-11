# SlipTöff 1.3.0 – független ellenőrzés (képnézegető + utójavítások)

Dátum: 2026-12-03 · Alap: `AUDIT-1.2.1-ellenorzes.md` · Vizsgálva: a forrás és a `dist\1.3.0` · A forráskódon nem módosítottam.

## Eredmény röviden

- **A két korábbi utótétel javítva van.** Az Ú1 (telepítő, `.old` és `.new` mappák) élő próbával, az Ú2 (ZIP-keret) kódolvasással ellenőrizve.
- **A nézegető alapjai jók:**
  - a képdekódolás korlátos (méret, memória, GIF-képkockák);
  - a társítás csak HKCU-t érint, és visszavonható;
  - a megnyitási kérések egyedi fájlokba kerülnek.
- **Két új, közepes hiba, mindkettő adatvesztéssel jár:**
  - a „Lomtárba” törlés bizonyos meghajtókon figyelmeztetés nélkül véglegesen töröl (élőben reprodukálva);
  - a forgatás mentése veszteséges, és eldobja a metaadatokat.
- **Egyéb:** a nézegető füsttesztje egyszer (3 futásból) lefagyott, és a `cargo fmt --check` hibát jelez.

## Amit futtattam

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test --workspace --release --locked` | 110 PASS, 0 FAIL, 11 ignored |
| `cargo clippy … -D warnings` | tiszta |
| `cargo fmt --check` | **FAIL**: egy fölösleges üres sor (`crates/sliptoff-app/src/shell.rs:498`). A `build-release.ps1` nem futtat fmt-ellenőrzést. |
| SHA256SUMS | egyezik (3/3) |
| Aláírás: exe, setup | aláírt, időbélyeggel, a nem exportálható kulccsal (`5039…C865`); `UnknownError` (önaláírt) |
| `smoke-viewer.ps1` a kiadott portable binárison | 1. futás: **FAIL**. A diavetítés indulása után a program nem reagált tovább, a 15 s-os belső időtúllépés sem lépett életbe, a script 40 s után leállította. 2. és 3. futás: PASS (8/8). |
| `smoke-features.ps1` ugyanezen | 33/33 PASS |
| Telepítő, Ú1-reprodukció (tesztazonosítóval) | lásd az Ú1 sort |
| Lomtár-viselkedés | lásd az N1 pontot |

## A korábbi utótételek

| # | Ellenőrzés | Állapot |
|---|---|---|
| **Ú1** – a telepítő törölte a `<név>.old` / `<név>.new` mappát | Élőben ellenőriztem: `Inst.old\backup.txt` és `Inst.new\backup.txt` mellett az új telepítés és a frissítés is 0-s kóddal lefutott, és mindkét fájl megmaradt. Az eltávolítás is rendben van. | ✅ javítva |
| **Ú2** – nem volt összesített ZIP-keret | `read_entry` `budget`-tel: legfeljebb 512 MB bejegyzésenként és 1 GiB fájlonként. Az útmutató képei összesen legfeljebb 4 GiB pixelt foglalhatnak (`steps/lib.rs:331-335`). | ✅ javítva |

## Új támadási felület

| Terület | Megállapítás | Értékelés |
|---|---|---|
| Képdekódolás (`crates/sliptoff-doc/src/picture.rs`) | Fájlméret ≤ 512 MB, oldalhossz ≤ 32768 px, max_alloc 2 GiB; GIF legfeljebb 2000 képkocka és 1 GiB. A WIC-ágon a dekódolás előtt méretellenőrzés van, a `w*h*4` u64-ben számolva, így nincs túlcsordulás. Az EXIF-et a `kamadak-exif` olvassa, a mezők csak szövegként jelennek meg. | ✅ rendben. Maradék kockázat: a WIC-kodekek (HEIC, RAW) a folyamaton belül futnak, ez nem a SlipTöff hatásköre. |
| Társítás (`crates/sliptoff-app/src/assoc.rs`) | Csak HKCU. ProgID, `Applications\<exe>`, `Capabilities`, `RegisteredApplications`; a nézegető kikapcsolásakor és eltávolításkor törlődik. A program nem próbálja megkerülni a UserChoice-t. | ✅ rendben, kisebb maradékokkal (lásd N5) |
| Kérésfájlok (`shell.rs:119-146`) | `mode\npath` formátum, egyedi fájlnevek, feldolgozás után törlés. A mappa a felhasználó saját helyi adatmappájában van. | ✅ rendben |
| Lomtár, átnevezés, áthelyezés (`app/viewer.rs`) | lásd N1, N2 és N6 | ⚠ |

## Új megállapítások

### N1 – Közepes: a „Törlés a Lomtárba” bizonyos meghajtókon figyelmeztetés nélkül végleg töröl
- **Hely:** `crates/sliptoff-app/src/shell.rs:500-520` (`recycle`): `FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI`.
- **Bizonyíték (élőben):** ugyanezekkel a jelzőkkel hívtam meg a `SHFileOperationW`-t egy `subst` meghajtón lévő fájlra. Az eredmény 0 (sikeres), a fájl eltűnt, és **nincs a Lomtárban**. Ugyanez a helyzet hálózati megosztáson, sok USB-meghajtón és a Lomtár méretkorlátja fölötti fájlnál: a `FOF_NOCONFIRMATION` miatt a Windows nem kérdez, hanem véglegesen töröl. A program „Lomtárba került” üzenetet jelez, a megerősítő párbeszédablak is a Lomtárat említi.
- **Javítás:**
  - Kerüljön be a `FOF_WANTNUKEWARNING` jelző, vagy `IFileOperation` kellene `FOFX_RECYCLEONDELETE`-tel, az eredmény ellenőrzésével.
  - Ha a meghajtón nincs Lomtár (`SHQueryRecycleBinW` hibát ad), külön kérdezzen: „Véglegesen törlöd?”.

### N2 – Közepes: a forgatás és tükrözés mentése veszteséges, és eldobja a metaadatokat
- **Hely:** `crates/sliptoff-app/src/app/viewer.rs:614-655` (`viewer_save_transform`)
- **Bizonyíték (kód):**
  - **JPEG:** teljes újrakódolás 95-ös minőséggel (veszteséges). Minden EXIF elvész (fényképezőgép, dátum, GPS), és az ICC-színprofil is.
  - **Animált GIF:** csak az első képkockát menti (`pic.first()`), **az animáció elvész**.
  - **16 bites PNG és TIFF:** 8 bitre esik vissza (RGBA8 pufferből ment).
  - **WebP:** az `image` crate kódolója csak veszteségmentes, ezért a fájl jellemzően többszörösére nő.
  - **Nem atomi írás:** a `File::create` előbb kiüríti az eredetit. Ha a kódolás közben hiba vagy összeomlás történik, a kép elvész.
- **Javítás:**
  - JPEG: az EXIF Orientation tag átírása, vagy veszteségmentes JPEG-forgatás (WIC `IWICBitmapEncoder` + `WICBitmapTransformOptions`, ahol támogatott); a metaadatok maradjanak meg.
  - Animált GIF és 16 bites kép esetén tiltás vagy figyelmeztetés.
  - Írás ideiglenes fájlba, utána `ReplaceFileW` vagy átnevezés.

### N3 – Alacsony/Közepes: a nézegető füsttesztje egyszer lefagyott
- **Bizonyíték:** Az 1. futásban az utolsó naplósorok: `viewer slideshow on`, majd `viewer shown c.png`. Utána nem jött sem `demo slideshow moved`, sem a belső `demo timeout` (15 s), a scriptnek 40 s után kellett leállítania a programot. Ez arra utal, hogy a UI-ciklus megállt, vagy nem rajzolt újra. Két ismételt futásban nem jött elő.
- **Javaslat:** Érdemes kivizsgálni. Lehetséges okok: a `request_repaint_after` takarásban vagy fókusz nélkül nem ébreszt, illetve holtpont a diavetítés és a háttérszálas betöltés között. Futtasd a tesztet 10-szer egymás után, vagy kapcsold be a `SLIPTOFF_FRAMELOG` naplózást.

### N4 – Alacsony: a bélyegképekhez a teljes képet dekódolja
- **Hely:** `picture::thumbnail` (`picture.rs`), `viewer_thumb` (`viewer.rs:279-304`)
- **Bizonyíték:** A 128 px-es bélyegképhez a `load` a teljes felbontást dekódolja, animált GIF-nél az összes képkockát (legfeljebb 1 GiB). Négy szál fut párhuzamosan, és mindegyik 2 GiB-ig foglalhat. Egy nagy fotókat tartalmazó mappában (50 MP, RAW) ez lassú, és a memóriacsúcs több GB lehet.
- **Javítás:** WIC `IShellItemImageFactory` vagy a beágyazott EXIF-bélyegkép használata; JPEG-nél méretezett dekódolás; GIF-nél csak az első képkocka.

### N5 – Alacsony: a társítás törlése után maradékok
- **Hely:** `assoc.rs` `unregister`, `crates/sliptoff-setup/src/ops.rs:851-859`
- **Bizonyíték (kód):**
  - A `.<ext>\OpenWithProgids` alól csak az értéket törli, a 34 kiterjesztésnél létrehozott üres kulcsok megmaradnak. A gépen a `.qoi` és a `.pbm` alatt most is üres `OpenWithProgids` kulcs van, ennek eredetét nem tudom bizonyítani.
  - Az `Applications\SlipTöff.exe` fájlnév szerint közös: ha egy portable és egy telepített példány is regisztrált, az egyik eltávolítása a másik bejegyzését is törli.
- **Javítás:** Az üres kulcs törlése akkor, ha a program hozta létre. Az `Applications` bejegyzés törlése előtt ellenőrizni kell a parancs útvonalát.

### N6 – Alacsony: kis- és nagybetűs átnevezést elutasít
- **Hely:** `viewer.rs:551-555`: a `to.exists()` NTFS-en igaz a `Foto` → `foto` átnevezésnél, ezért a program „már létezik” üzenettel elutasítja.
- **Javítás:** Ha a két útvonal csak kis- és nagybetűben tér el, legyen engedélyezve.

### N7 – Alacsony: rustfmt
- `cargo fmt --check` hibát jelez a `shell.rs:498` sornál. Érdemes a `build-release.ps1` ellenőrzései közé felvenni.

## Funkcionális ellenőrzés (nézegető)

| Funkció | Hogyan ellenőriztem | Eredmény |
|---|---|---|
| Megnyitás dupla kattintással (parancssor), a mappa képeivel | smoke-viewer | ✅ |
| Lapozás | smoke-viewer | ✅ |
| Forgatás és mentés | smoke-viewer (PNG) | ✅ működik; JPEG/GIF esetén lásd N2 |
| Átnevezés | smoke-viewer | ✅ (kis- és nagybetűs eltérés: N6) |
| Törlés a Lomtárba | smoke-viewer (helyi meghajtó) | ✅ helyben; más meghajtón: N1 |
| Diavetítés, teljes képernyő | smoke-viewer | ✅ 2/3 futásban, lásd N3 |
| EXIF-tájolás, EXIF-mezők, GIF-képkockák, természetes sorrend | unit tesztek (`picture.rs`) | ✅ |
| Kapcsoló (Beállítások → Funkciók → Képnézegető) | kód: `app.rs:739, 2653, 4041, 4196`; kikapcsoláskor a társítás törlődik | ✅ (kód alapján) |
| HU/EN/DE | 53 `viewer-*` kulcs mindhárom nyelvben; a kulcskészletek egyezését teszt ellenőrzi | ✅ |
| Alapértelmezett alkalmazásként bejegyzés | kód és ignored unit teszt; élőben nem regisztráltam a valódi azonosítót, hogy ne módosítsam a gép társításait | ◐ |
| Nagyítás egérgörgővel, húzás, bélyegképsáv | nincs automatikus teszt; kód alapján | ◐ |

## Javaslat

1. **N1** és **N2**: mindkettő adatvesztés, és egyenként néhány soros javítás.
2. **N3** kivizsgálása (ismételt futtatással).
3. N4–N7, amikor sorra kerülnek.
