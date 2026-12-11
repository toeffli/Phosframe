# SlipTöff 1.3.4 – független audit, javításokkal

Dátum: 2026-12-05 · Vizsgálva: a forrás, a `dist\1.3.3` és a `dist\1.3.4` · Alap: `AUDIT-1.2.0.md` és az utána következő ellenőrzések

A forráskódon nem módosítottam, mert a fejlesztési thread párhuzamosan dolgozik rajta. A javításokat egy másolaton készítettem el és teszteltem. Kész patch-ként itt vannak: **`audit-patches/audit-1.3.4-javitasok.patch`** (a `git apply --check` a jelenlegi forrásra hiba nélkül lefut).

## Eredmény röviden

A program összességében jó állapotban van:
- a fuzz-tesztben 7000 hibás képből egy sem okozott összeomlást;
- a binárisban nincs hálózati kód;
- a három nyelv kulcskészlete teljes (700/700/700);
- az app crate-ben nincs `unwrap()`;
- az indulás 0,65 s.

**Négy javítandó dolgot találtam.** Hármat élőben reprodukáltam, a negyedik kódolvasásból jön (a jelenlegi programban nem érhető el). A javítás mind a négyhez benne van a patch-ben:

| # | Súlyosság | Mi a hiba | Patch |
|---|---|---|---|
| **F1** | Közepes (1.3.4-es újdonság) | Az **1, 2 és 4 bites szürke PNG**, ha átlátszó színe van (tRNS), forgatás után **hibás fájl lesz**. A Pillow nem nyitja meg („Truncated tRNS chunk”). | ✅ |
| **F2** | Közepes | A **DOCX- és PPTX-export érvénytelen XML-t ír**, ha a szövegben vezérlőkarakter van, például függőleges tabulátor. Ilyen kerül a szövegbe, ha Wordből másolnak be egy sortörést. A Word az ilyen fájlt jellemzően nem nyitja meg. | ✅ |
| **F3** | Alacsony | A **PDF-exportban** egy korai hibakilépés a krilla könyvtárban `assert`-pánikot okoz. A `panic=abort` miatt ez az **egész program összeomlását** jelenti. Most csak 0 méretű lépésképpel érhető el, ilyet a program nem hoz létre. | ✅ |
| **F4** | Alacsony | Ha a `.slipguide` mentése meghiúsul, egy félig írt `.slipguide.tmp` fájl marad a mappában. | ✅ |
| F5 | Infó | Régi (fájllista nélküli) telepítésnél az eltávolító az egész mappát rekurzívan törli. | – (javaslat) |
| F6 | Apróság | `STATUS.md`: a `scripts\test-admin.ps1` útvonalban a `\t` tabulátorként jelenik meg. | – |

## Amit futtattam

| Ellenőrzés | 1.3.3 | 1.3.4 |
|---|---|---|
| `cargo test --workspace --release --locked` | 111 / 0 / 12 | **115 PASS / 0 FAIL / 12 ignored** |
| `cargo clippy … -D warnings` / `cargo fmt --check` | tiszta / tiszta | tiszta / tiszta |
| SHA256SUMS | 3/3 | 3/3 |
| Aláírás (exe, setup) | `5039…C865`, időbélyeggel | `5039…C865`, időbélyeggel (`UnknownError`, mert önaláírt) |
| `smoke-viewer.ps1` / `smoke-features.ps1` a portable binárison | PASS / PASS | 2/2 PASS / PASS |
| A palettás és packed PNG forgatásának élő próbája | – | 224 generált fájl, lásd F1 |
| JPEG-fuzz (`load`, `thumbnail`, `save_transformed`) | 4000 mutáns, 0 pánik | – |
| PNG-fuzz (`save_transformed`, `png_copy_chunks`) | 3000 mutáns, 0 pánik | – |
| Exportok szélsőséges adatokkal (HTML, MD, DOCX, PPTX, PDF, GIF, `.slipguide`) | lásd F2–F4 | – |
| Hálózati DLL-ek és URL-ek a binárisban | nincs `winhttp`, `wininet`, `ws2_32` vagy `urlmon` | – |
| Indulás és memória (portable, üresjárat) | 0,65 s az első bemenetig; 146 MB privát memória, 27 szál | – |
| i18n | hu/en/de 700/700/700 kulcs, fájlonként egyezik | – |

## Megállapítások

### F1 – Közepes: a szürke, átlátszó színű packed PNG forgatás után hibás fájl lesz (1.3.4)
- **Hely:** `crates/sliptoff-doc/src/picture.rs`, `png_turn_packed` → `e.set_trns(t)`
- **Élő próba:** Pillow-val 224 tesztfájlt készítettem: palettás 1/2/4/8 bites és szürke 1/2/4 bites képeket, váltott soros (interlaced) és sima változatban, átlátszó színnel és anélkül, véletlen méretben (1–37 × 1–23 px). Mindegyiket 8 forgatás- és tükrözéskombinációval mentettem, és az eredményt összevetettem a Pillow-val kiszámolt várt képpel.
  - **176/176 eset hibátlan.** A pixelek pontosan egyeznek, a színtípus és a bitmélység megmaradt, a PLTE és a tRNS megmaradt, a CRC-k jók.
  - **48/48 eset hibás: minden átlátszó színű szürke 1, 2 és 4 bites kép.** Az eredeti tRNS chunk 2 bájtos (`00 55`), a mentett 1 bájtos (`55`). A PNG-szabvány szürke képnél 2 bájtot ír elő, ezért a Pillow nem tudja megnyitni a fájlt.
- **Ok:** a `png` crate dekódere (0.18.1, `stream.rs:1360-1368`) 16 bitnél kisebb szürke képnél 1 bájtra rövidíti a tRNS-t, az enkóder viszont úgy írja vissza, ahogy kapta.
- **Javítás (patch):** szürke képnél, ha a tRNS 1 bájtos, a program `[0, v]` formában írja vissza. Új egységteszt: `grey_key_of_packed_png_stays_two_bytes`. A javított másolaton a 224 eset mind hibátlan.

### F2 – Közepes: a DOCX és PPTX vezérlőkarakter esetén érvénytelen XML
- **Hely:** `crates/sliptoff-steps/src/export.rs:213` (`esc`). A HTML, a DOCX és a PPTX is ezt használja.
- **Élő próba:** egy lépés leírásában `"Első sor\u{B}második sor"` (függőleges tabulátor, ez a Word sortörése vágólapon). Az eredmény: a `word/document.xml`, illetve a `ppt/slides/slide2.xml` **nem jól formált XML** (Python `xml.dom.minidom`). Ugyanez a helyzet a többi 0x00–0x1F vezérlőkarakterrel és az U+FFFE/U+FFFF karakterrel. Ezek automatikusan is bekerülhetnek: ablakcímből, UIA-elemnévből vagy gépelt szövegből.
- **Javítás (patch):** az `esc` a függőleges tabulátort és a lapdobást sortörésre cseréli, a többi tiltott karaktert szóközre. Új egységteszt: `control_characters_keep_office_xml_valid`.
- **Ami rendben van:** a HTML-ben a `<script>` és a `"` escape-elve van. A Markdown-exportban a `[x](javascript:…)` link nem működik, mert a `[` és a `]` escape-elve van.

### F3 – Alacsony: a PDF-exportban egy hibakilépés az egész programot leállíthatja
- **Hely:** `export.rs:949-952` és `992-996`: `push_transform` → `Size::from_wh(w, h).ok_or("size")?` → `pop`.
- **Élő próba:** a próbaprogram egy 0×0-s lépésképpel fut. A `?` a `pop` előtt kilép a függvényből, a krilla `Surface::drop` `assert!(self.push_instructions.is_empty())` pánikot dob (`krilla-0.8.2/src/surface.rs:623`). A kiadott programban `panic=abort` van, vagyis ez összeomlás, és a mentetlen munka elvész.
- **Elérhetőség:** a vágás (`ops::crop`, `recorder.rs:378-393`) és a `.slipguide`-betöltés („Zero width not allowed”) megakadályozza a 0 méretű képet. Ma ez tehát nem érhető el, a javítás megelőző jellegű.
- **Javítás (patch):** a méretet a `push_transform` előtt számolja ki. A logónál hibás méret esetén a logó kimarad.

### F4 – Alacsony: sikertelen mentés után `.slipguide.tmp` marad
- **Hely:** `crates/sliptoff-steps/src/lib.rs:302-324`
- **Élő próba:** egy 0×0-s lépés mentésénél az eredmény `Err("Zero width not allowed")`, és a mappában ott maradt a `branded+empty.slipguide.tmp` fájl.
- **Javítás (patch):** hiba esetén a temp fájl törlődik.

### F5 – Infó: fájllista nélküli telepítés eltávolítása
- **Hely:** `crates/sliptoff-setup/src/ops.rs:1062-1063`: ha a `Record.files` üres (`#[serde(default)]`, azaz egy fájllista előtti, régi telepítés), a parancs `rmdir /s /q "<mappa>"`. Ez a felhasználó által a mappába tett fájlokat is törli.
- **Javaslat:** üres lista esetén csak az ismert termékfájlokat törölje (`SlipTöff.exe`, `uninstall.exe`, `install.json`, `i18n\`, `docs\`, licencfájlok), a mappát pedig csak akkor, ha üres maradt. Erre nem írtam patch-et, mert ez viselkedésbeli döntés.

### F6 – Apróság
- `STATUS.md`, az 1.3.3-as sor: a `scripts	est-admin.ps1` útvonalban a `\t` tabulátor lett.

## Az 1.3.4 állításai

| Állítás | Ellenőrzés | Állapot |
|---|---|---|
| A1: a palettás és 1/2/4 bites PNG megtartja a színtípust, a bitmélységet, a PLTE-t és a tRNS-t | 176/176 eset pixelre pontos, a színtípus megmaradt, az interlaced képek is jók. **Kivétel: a szürke, átlátszó színű képek (F1).** | ◐ |
| A2: a funkciómátrix sora javítva | `03-funkciomatrix.md`: „csak veszteségmentesen: JPEG … PNG … más formátumnál a szerkesztőből exportálás” | ✅ |
| 115 teszt, clippy és fmt tiszta | megerősítve | ✅ |

## Ami továbbra is nyitott (ismert, a fejlesztés jelezte)
- az `app.rs` szétbontása és a tálcán futó program memóriahasználata: az 1.4.0-ra tervezve;
- a nyomtató és a gépszintű telepítés élő próbája rendszergazdai jóváhagyással (`scripts\test-admin.ps1`): ehhez Andor kell.

## Javaslat
1. Az `audit-patches/audit-1.3.4-javitasok.patch` beolvasztása (F1–F4, 2 új teszt; a másolaton a tesztek, a clippy és az fmt zöld), utána egy 1.3.5 kiadás.
2. Az F5 eldöntése a telepítő következő módosításakor.
