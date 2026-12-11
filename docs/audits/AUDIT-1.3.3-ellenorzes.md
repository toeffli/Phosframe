# SlipTöff 1.3.3 – független ellenőrzés (a forgatás mentése)

Dátum: 2026-12-05 · Alap: `AUDIT-1.3.2-ellenorzes.md` · Vizsgálva: a forrás és a `dist\1.3.3` · A forráskódon nem módosítottam.

## Eredmény röviden

**Nyitott hiba nem maradt, csak két apróság.**
- A P1–P3 (APNG, PBM/PGM/PPM, EXIF-es PNG) javítva van.
- A forgatás mentése most csak két esetben ír a fájlba, ezt élő próbával ellenőriztem. JPEG-nél csak az EXIF tájolását írja át. Animáció és EXIF nélküli PNG-nél a pixeleket és a metaadatokat veszteség nélkül menti.
- Minden más formátumot elutasít, és a fájl bájtra azonos marad.

A tétellista a mentés témakörében lezárható.

## Amit futtattam

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test --workspace --release --locked` | 111 PASS, 0 FAIL, 12 ignored |
| `cargo clippy … -D warnings` / `cargo fmt --check` | tiszta / tiszta |
| SHA256SUMS | egyezik (3/3) |
| Aláírás | exe és setup aláírt, időbélyeggel, a `5039…C865` kulccsal; `UnknownError` (önaláírt) |
| `smoke-viewer.ps1` a kiadott portable binárison | 3/3 futás PASS |
| `smoke-features.ps1` | PASS |
| `save_transformed` élő próba | saját próbaprogram (a forrást nem módosítja), Pillow-val készült 15 tesztfájlon; az eredményt Pillow-val olvastam vissza |

## Élő próba: `save_transformed`, 90°-os forgatás

| Fájl | Eredmény | Ellenőrzés |
|---|---|---|
| `a.tif`, `a.bmp`, `a.ico`, `a.gif`, `a.tga`, `a.webp` | `Err(Unsupported)` | a fájl bájtra azonos ✅ |
| `anim.png` (APNG, 2 képkocka) | `Err(Unsupported)` | a fájl bájtra azonos ✅ (P1 javítva) |
| `bw.pbm`, `g.pgm`, `c.ppm` | `Err(Unsupported)` | a fájl bájtra azonos ✅ (P2 javítva) |
| `exif6.png` (eXIf, Orientation=6) | `Err(Unsupported)` | a fájl bájtra azonos ✅ (P3 javítva) |
| `meta.png` (tEXt, iTXt, 300×150 DPI) | `Ok(Lossless)` | a pixelek pontosan elfordultak, a szöveg megmaradt, a DPI 150×300 lett ✅ |
| `meta.png` 270°-os forgatás és vízszintes tükrözés | `Ok(Lossless)` | a pixelek pontosan egyeznek a várt eredménnyel, a metaadatok megmaradtak ✅ |
| `deep16.png` (16 bites szürke) | `Ok(Lossless)` | 16 bites maradt, a pixelek egyeznek ✅ |
| `pal.png` (16 színű paletta) | `Ok(Lossless)` | a pixelek egyeznek, a fájl RGB lett (lásd A1) |
| `o.jpg` (EXIF: Orientation=1, Make) | `Ok(Orientation)` | Orientation=6, a Make megmaradt, a képadat bájtra azonos ✅ |

Kódolvasás (`picture.rs:427-496`): a mentés `match`-ében csak két ág ír a fájlba, a JPEG és a `F::Png if !acTL && !eXIf`; minden más ág `Unsupported`. A `png_has_chunk` az IEND-nél megáll, és csonka fájlon sem olvas túl. A doc-komment és az `Unsupported` leírása naprakész.

## Apróságok (nem blokkolnak)

- **A1:** A palettás PNG RGB-ként mentődik. A pixelek pontosan megmaradnak, csak a fájl nagyobb lesz. Ugyanígy az 1, 2 és 4 bites PNG 8 bitesként mentődik.
- **A2:** A `docs/03-funkciomatrix.md:194` sor még mindig ezt írja: „JPEG 95-ös minőséggel újratömörítve”. Ez már nem igaz, javítani kell rá: „JPEG: EXIF-tájolás, PNG: veszteségmentes, más formátum: csak nézet”.

## Összegzés az audit kezdete óta

Az 1.2.0-s audit kritikus és magas tételei az 1.2.1-ben javultak. Az 1.2.1, az 1.3.0, az 1.3.1 és az 1.3.2 ellenőrzésében talált utótételek (Ú1–Ú2, N1–N7, P1–P3) mind javítva vannak. Nyitva csak a korábban is jelzett, hosszabb távú tételek maradtak:
- a kódminőség (az app crate szétbontása);
- a tálcán futó program memóriahasználata;
- a nyomtató és a gépszintű telepítés élő próbája a UAC miatt (`scripts\test-admin.ps1`).
