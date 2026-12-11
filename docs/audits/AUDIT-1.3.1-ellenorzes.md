# SlipTöff 1.3.1 – az N1–N7 javítások független ellenőrzése

Dátum: 2026-12-05 · Alap: `AUDIT-1.3.0-ellenorzes.md` · Vizsgálva: a forrás és a `dist\1.3.1` · A forráskódon nem módosítottam.

## Eredmény röviden

Az N1, N3, N4, N5, N6 és N7 javítva van. **Az N2 csak részben.** A JPEG-forgatás most már tényleg veszteségmentes, és megtartja az EXIF-et. Három formátumnál viszont a program élőben is adatot veszített, miközben „veszteségmentes” mentést jelzett:
- a **többoldalas TIFF** csak az első oldallal maradt meg;
- a **többméretes ICO** csak egy mérettel;
- a **PNG szöveges és DPI-metaadatai** elvesztek.

## Amit futtattam

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test --workspace --release --locked` | 110 PASS, 0 FAIL, 12 ignored |
| `cargo clippy … -D warnings` | tiszta |
| `cargo fmt --check` | tiszta (a `build-release.ps1` is ellenőrzi, 43. sor) |
| SHA256SUMS | egyezik (3/3) |
| Aláírás | exe és setup aláírt, időbélyeggel, a `5039…C865` kulccsal; `UnknownError` (önaláírt) |
| `smoke-viewer.ps1` a kiadott portable binárison | **5/5 futás PASS** |
| `smoke-features.ps1` | PASS |
| `SHQueryRecycleBinW` élő próba | lásd N1 |
| `save_transformed` élő próba: saját próbaprogram (a forrást nem módosítja), Pillow-val készült tesztfájlokon, az eredményt Pillow-val visszaolvasva | lásd N2 |

## Tételenként

| # | Ellenőrzés | Állapot |
|---|---|---|
| **N1** – Lomtár | Élőben: `SHQueryRecycleBinW` a `C:`, `D:` és `E:` meghajtón `S_OK`, `subst` meghajtón és `\\localhost\C$` megosztáson `0x80070003`, egy `G:` meghajtón `0x80004005`. Vagyis pontosan ott jelez hibát, ahol a Windows Lomtár nélkül törölne. A `recycle()` ilyenkor nem töröl. A nézegető külön piros „végleges törlés?” kérdést tesz fel, és ott az Enter nem hagy jóvá, csak a gomb (`viewer.rs:1117-1118`). Ha a Windows mégis véglegesen törölne (például a fájl nagyobb a Lomtárnál), a `FOF_WANTNUKEWARNING` figyelmeztet. | ✅ javítva. Apróság: a `has_recycle_bin` a párbeszédablak minden képkockájánál lefut (`viewer.rs:1098`), ami lassú hálózati útvonalon akadást okozhat. |
| **N2** – forgatás mentése | lásd az **N2-maradék** pontot | ◐ részben |
| **N3** – füstteszt-lefagyás | A teszt most AlwaysOnTop módban fut, és egy 30 s-os watchdog leállítja a folyamatot, ha nem halad. 5/5 futás PASS. | ✅ a teszt stabil. A kód kommentje szerint az ok az volt, hogy a takarásban lévő ablak nem kap képkockát. A felhasználónál ennek csak annyi a hatása, hogy takarásban a diavetítés megáll, ez elfogadható. |
| **N4** – bélyegképek | `thumbnail` → WIC-skálázó (JPEG: méretezett DCT), a tájolás a fájlfejlécből jön; tartalék esetén csak az első képkocka | ✅ javítva (kód alapján) |
| **N5** – társítási maradékok | Az üres `OpenWithProgids` és `.ext` kulcsok törlődnek. Az `Applications\<exe>` kulcs csak akkor törlődik, ha a parancsa erre a példányra mutat (az alkalmazásban és az eltávolítóban is). A két kiterjesztéslistát (app és setup) egységteszt tartja egyezésben (`ops.rs:1250`). | ✅ javítva. Apróság: az eltávolító részszöveg-egyezéssel ellenőriz (`contains(dir)`), így a `…\SlipTöff` útvonal a `…\SlipTöff2\…` útvonalra is illeszkedik. Gépszintű telepítésnél csak az eltávolító felhasználó HKCU-ját takarítja. |
| **N6** – kis- és nagybetűs átnevezés | `viewer.rs:570` `case_only` → engedélyezve | ✅ javítva (kód alapján) |
| **N7** – rustfmt | tiszta, és bekerült a buildbe | ✅ javítva |

## N2-maradék – Közepes: „veszteségmentes” mentésnél három formátumban adat vész el

- **Hely:** `crates/sliptoff-doc/src/picture.rs:453-493` (`save_transformed`, PNG/TIFF/BMP/TGA/ICO/QOI/PNM/GIF ág)
- **Élő próba:** Tesztfájlokat hoztam létre, 90°-ban elforgattam őket a `save_transformed` függvénnyel, majd Pillow-val visszaolvastam:

  | Fájl | Visszatérési érték | Mi lett a fájllal |
  |---|---|---|
  | `multi.tif` (2 oldal, 300 DPI) | `Ok(Lossless)` | **1 oldal**, a DPI elveszett |
  | `multi.ico` (16, 32, 64 px) | `Ok(Lossless)` | **csak a 64 px-es méret** maradt meg |
  | `meta.png` (tEXt „Author”, 300 DPI) | `Ok(Lossless)` | a szöveges és a DPI-metaadat **elveszett** (az ICC-profilt a kód megtartja) |
  | `deep16.png` (16 bites) | `Ok(Lossless)` | 16 bites maradt ✅ |
  | `pal.gif` (200 színű paletta) | `Ok(Lossless)` | 0 pixel változott ✅ |
  | `orient.jpg` (EXIF, Orientation=1, Make) | `Ok(Orientation)` | Orientation=6, a Make megmaradt, a pixelek érintetlenek ✅ |
  | `noexif.jpg` | `Ok(Orientation)` | minimális EXIF Orientation=6 ✅ |
  | `noorient.jpg` (EXIF van, Orientation nincs) | `Err(NoLosslessJpeg)` | elutasítva, a fájl érintetlen ✅ |

- **Javítás:**
  - A TIFF-et utasítsa el, ha egynél több oldala van. Egyoldalas TIFF-nél a DPI-t és az EXIF-et át kell vinni, vagy figyelmeztetni kell.
  - Az ICO-t utasítsa el, ha egynél több mérete van. Jobb megoldás, ha minden méretet egyenként forgat.
  - PNG-nél az ismeretlen ancillary chunkokat (tEXt/iTXt/zTXt, pHYs, eXIf, tIME) a kódolás után változatlanul vissza kell másolni, vagy legalább a `pHYs`-t és a szöveges chunkokat.
  - Amíg ez nincs meg, a felület ne írja ki, hogy „veszteségmentes”.
- A temp fájl és az átnevezés atomi, ez rendben van. Mellékhatás: a fájl létrehozási ideje és egyedi ACL-je nem marad meg, mert új fájl jön létre. Ez kisebb ügy.

## Javaslat

1. Az N2-maradék javítása: a többoldalas TIFF és a többméretes ICO elutasítása, a PNG-metaadatok átvitele. Ez kis munka.
2. A többi tétel lezárható.
