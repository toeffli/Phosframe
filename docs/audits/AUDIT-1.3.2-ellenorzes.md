# SlipTöff 1.3.2 – az 1.3.1-es maradékok független ellenőrzése

Dátum: 2026-12-05 · Alap: `AUDIT-1.3.1-ellenorzes.md` · Vizsgálva: a forrás és a `dist\1.3.2` · A forráskódon nem módosítottam.

## Eredmény röviden

Az 1.3.1-ben talált három adatvesztés megszűnt, és a két apróság is javítva van. A TIFF, az ICO, a BMP és a GIF mentését a program most elutasítja, a fájl érintetlen marad. A PNG szöveges és DPI-metaadata megmarad, és a DPI a forgatással együtt fordul.

Az élő próba **három új esetet** talált, amikor a program „veszteségmentes” mentést jelez, de a fájl sérül vagy rosszul fordul:

| # | Súlyosság | Mi történik |
|---|---|---|
| **P1** | Közepes | Az **animált PNG-ből (APNG)** csak az első képkocka marad meg. |
| **P2** | Közepes | A **PBM, PGM és PPM** fájlokból PAM formátum (`P7`) lesz, az eredeti kiterjesztéssel. Más programok ezt nem tudják megnyitni. |
| **P3** | Alacsony | Ha egy PNG-ben EXIF-tájolás van (5–8), a **tükrözés a rossz tengely** mentén történik. |

## Amit futtattam

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test --workspace --release --locked` | 111 PASS, 0 FAIL, 12 ignored |
| `cargo clippy … -D warnings` / `cargo fmt --check` | tiszta / tiszta |
| SHA256SUMS | egyezik (3/3) |
| Aláírás | exe és setup aláírt, időbélyeggel, a `5039…C865` kulccsal; `UnknownError` (önaláírt) |
| `smoke-viewer.ps1` a kiadott portable binárison | 3/3 futás PASS |
| `smoke-features.ps1` | PASS |
| `save_transformed` élő próba | saját próbaprogrammal (a forrást nem módosítja), Pillow-val készült tesztfájlokon; az eredményt Pillow-val olvastam vissza |

## A fejlesztő állításai tételenként

| Állítás | Ellenőrzés | Állapot |
|---|---|---|
| A TIFF, ICO, BMP és GIF mentése `Unsupported` | Élőben mind a négy `Err(Unsupported)`, a fájl bájtra azonos maradt. | ✅ |
| A PNG metaadatai megmaradnak, a pHYs x és y értéke negyedfordulatnál felcserélődik | `meta.png` (tEXt, iTXt, 300×150 DPI) → a chunkok megmaradtak, a DPI 150×300 lett, a pixelek pontosan elfordultak, a CRC érvényes (a Pillow hiba nélkül olvassa). | ✅ |
| Csak a PNG, QOI, PNM és TGA fájlokat írja újra | A **TGA-t nem írja újra**: a sima és az RLE-tömörített TGA is `Unsupported` lett, mert az `image::guess_format` a TGA-t nem ismeri fel (nincs „magic” bájtja). Ez nem okoz kárt, csak eltér az állítástól. A **PNM ág hibás**, lásd P2. | ◐ |
| Apróság 1: a Lomtár-lekérdezés párbeszédablakonként egyszer fut | `viewer.rs:1101-1102`: `delete_bin.get_or_insert_with(…)`, bezáráskor nullázódik (1135, 1139) | ✅ |
| Apróság 2: pontos útvonal-egyezés a társítás törlésekor | `ops.rs:866-880`: a parancsból kiveszi a program útvonalát, és kisbetűsítve pontosan összeveti; `assoc.rs:332` egységteszt | ✅ |

## Új megállapítások

### P1 – Közepes: az animált PNG-ből csak az első képkocka marad meg
- **Hely:** `crates/sliptoff-doc/src/picture.rs:456-491`
- **Élő próba:** `anim.png` (3 képkocka, `acTL`/`fcTL`/`fdAT` chunkok) 90°-os forgatása → `Ok(Lossless)`. Utána a fájl 1 képkockás, az `acTL`, `fcTL` és `fdAT` chunkok elvesztek.
- **Javítás:** Ha az eredetiben van `acTL` chunk, a mentés adjon `Unsupported` eredményt, ugyanúgy, mint a GIF-nél.

### P2 – Közepes: a PBM, PGM és PPM fájlokból PAM lesz
- **Hely:** ugyanott, a nem PNG ág: `img.write_to(…, F::Pnm)`
- **Élő próba:** a `bw.pbm` (`P4`), a `g.pgm` (`P5`) és a `c.ppm` (`P6`) forgatás után mind `P7` (PAM) fejlécet kapott, az eredeti kiterjesztés megmaradt. A Pillow a `.pbm` és a `.pgm` fájlt nem tudja megnyitni („cannot identify image file”). A PAM-ot sok program nem ismeri. A PBM mérete 109 bájtról 867-re nőtt.
- **Javítás:** `image::codecs::pnm::PnmEncoder::with_subtype` az eredeti altípussal (Bitmap, Graymap vagy Pixmap, bináris kódolással), vagy a PNM elutasítása.

### P3 – Alacsony: EXIF-tájolású PNG-nél a tükrözés a másik tengely mentén történik
- **Hely:** ugyanott. A megjelenítés alkalmazza a PNG `eXIf` tájolását (`picture.rs:169-178`). A mentés viszont a nyers pixeleket forgatja vagy tükrözi, és az `eXIf` chunk változatlanul visszakerül a fájlba.
- **Élő próba:** `exif6.png` (Orientation=6). A 90°-os forgatás jó eredményt adott, mert két forgatás sorrendje felcserélhető. A vízszintes tükrözés után viszont a kép **függőlegesen tükrözve** jelenik meg.
- **Javítás:** PNG-nél is a `compose_orientation` kellene: csak az `eXIf` Orientation értékét kell átírni, ahogy a JPEG-nél. Másik megoldás, hogy a program először alkalmazza a tájolást a pixelekre, és az Orientation értékét 1-re állítja.

### Egyéb apróságok
- A palettás PNG RGB-ként mentődik. A pixelek pontosan megmaradnak, de a fájl nagyobb lesz, és a paletta elvész. Ugyanígy az 1 bites PNG 8 bites szürkeként mentődik.
- A `save_transformed` doc-kommentje (`picture.rs:418-421`) még a TIFF-et, a BMP-t és az ICO-t is felsorolja a támogatott formátumok között.

## Javaslat

1. P1 és P2: néhány soros javítás, utána a forgatás mentése minden formátumra rendben van.
2. P3, amikor sorra kerül.
