# SlipTöff 1.4.0 – független ellenőrzés

Dátum: 2026-12-05 · Alap: `AUDIT-1.3.5-ellenorzes.md` · Vizsgálva: a forrás, a `dist\1.4.0` és a `docs\08-hianyzo-funkciok.md` · A forráskódon nem módosítottam.

## Eredmény röviden

A program 1.4.0-s kiadása rendben van:
- a J1-patch változatlanul bekerült;
- az `App` öt állapotcsoportra bontása nem változtat a működésen;
- a lista 20 funkciója kapcsolható, a kapcsolók ténylegesen hatnak, és a feliratuk magyarul, angolul és németül is megvan.

Két dolgot érdemes tudni:

1. **A füsttesztek egy fejlesztői eszközben adatvesztést okozhatnak (Közepes).** Ha valaki egy valódi portable SlipTöff mellett futtatja őket, a `Data` mappát (rögzítések, könyvtár, beállítások) és a `portable.flag` fájlt is törlik. Ezt élőben reprodukáltam. Kész javítás: **`audit-patches/audit-1.4.0-smoke-guard.patch`**.
2. **A 20 funkció közül öt szűkebb, mint amit a kutatási dokumentum leír.** A funkciómátrix pontosan azt írja le, ami elkészült, de a `08-hianyzo-funkciok.md` „mind elkészült” állítása így túlzó. Ezek funkcióbővítések, nem hibák, ezért patch-et nem írtam rájuk. A lista lent van.

## Amit futtattam

| Ellenőrzés | Eredmény |
|---|---|
| `cargo test --workspace --release --locked` | 118 PASS, 0 FAIL, 12 ignored |
| `cargo clippy … -D warnings` / `cargo fmt --check` | tiszta / tiszta |
| SHA256SUMS | egyezik (3/3) |
| Aláírás (exe, setup) | `5039…C865`, időbélyeggel; `UnknownError` (önaláírt) |
| J1-patch | `ops.rs` a sorvégeket nem számítva azonos az általam küldött változattal |
| Mind a 11 nem telepítős füstteszt a portable binárison | capture, features, hotkeys, library, print, recovery, scroll, steps, video, viewer: PASS. smoke-shell: lásd lent |
| A 21 funkciókapcsoló | lásd lent |

**smoke-shell:** tiszta, terheletlen gépen 3/3 PASS (privát working set 73–75 MB, üresjárati CPU 0,02–0,15 %). Két futás egyszer elbukott:
- Az egyik az üresjárati CPU-n bukott el (0,73 %), miközben a háttérben `cargo test` futott, tehát terhelés alatt.
- A másik egy közvetlenül utána indított futás volt: az előző futás még leálló példánya miatt a teszt rossz folyamatot figyelt. Ezt kivizsgáltam. A program a leállás körülbelül 100 ms-a alatt kapott indítást az előző példánynak adja át, így az az indítás elvész; 200 ms után már rendben indul. Ez a gyakorlatban nem zavaró (infó).

## Az `App` szétbontása (VideoState, ShareState, LibraryState, CaptureState, ScriptState)

- **Mezők:** a 1.3.5-ös `App` 101 mezője és a 1.4.0-s `App` plusz az öt csoport mezői név és típus szerint azonosak. Nincs hiányzó, új vagy módosított típusú mező.
- **Kezdőértékek:** az `App::new` mind a 101 kezdőértéke azonos.
- **Függvények:** a `sliptoff-app/src` 220 függvényét összevetettem a 1.3.5-ös forrással. Az összevetés előtt a `.video.`, `.share.`, `.script.`, `.library.` és `.cap.` csoportelőtagot kivettem a hivatkozásokból, a szóközöket pedig egységesítettem. Egyik változatban sincs olyan függvény, ami a másikból hiányzik. 8 függvény törzse tér el, és mindegyiknél csak a rustfmt sortördelése (`self` és `.x` külön sorban), egy záró vessző vagy egy `return;` a különbség. Logikai eltérés nincs.

## A hiányzó funkciók listája (`docs/08-hianyzo-funkciok.md`)

Mind a 20 funkcióhoz, és a képnézegetőhöz is, van kapcsoló a Beállítások → Funkciók listában (`settings_page.rs:20-40`). Mindegyik `feat-*` felirat megvan a `hu`, `en` és `de` fájlban (632/632/632 kulcs), és mindegyik kapcsoló ténylegesen hat a kódban (példák: `capture_flow.rs:36` asztal elrejtése, `:151` gyorspanel; `editor_page.rs:14-16` szépítés, vonalzó, rajzeszközök; `video_page.rs:111-112` összeomlásbiztos videó, billentyűk; `steps_page.rs:320, 995, 1302` lépés-zoom, kézikönyv, tippek). A #8-nak (fájlnévsablon) nincs ki-be kapcsolója, mert az egy beállítás. Ez rendben van, de a „mind kapcsolható” állítás erre a tételre nem pontos.

**Ahol a megvalósítás szűkebb a kutatási dokumentumnál** (a mátrix 9. szakasza a szűkebb változatot írja le, ezért ez nem dokumentációs hiba, hanem hiányzó részfunkció):

| # | A 08-as dokumentum szerint | Ami elkészült | Ami hiányzik |
|---|---|---|---|
| 2 | Tűzés: átlátszóság, nagyítás, **átkattinthatóság** | átlátszóság, nagyítás | átkattintható (click-through) mód |
| 5 | Színpipetta: HEX/RGB/**HSL** | HEX/RGB, előzmények | HSL formátum |
| 11 | Asztal elrejtése **és értesítések némítása** felvétel alatt | asztali ikonok | értesítések némítása |
| 12 | Vonalzó **az overlay-en** és a szerkesztőben | szerkesztő (Y) | vonalzó a rögzítési overlay-en |
| 15 | Lépésrögzítés: **szünet / folytatás** / lépés elvetése | lépés elvetése | szünet és folytatás a lépésrögzítőben (a videónál van) |

Javaslat: vagy a 08-as dokumentum állapotsora mondja ki, hogy ezek a részek hiányoznak, vagy a következő kiadásba kerüljenek be. A #5 (HSL) és a #15 (szünet) kis munka.

## Új megállapítás

### S1 – Közepes (fejlesztői eszköz): a füsttesztek törlik egy valódi portable telepítés adatait
- **Hely:** `scripts\smoke-*.ps1` (11 script): `Remove-Item $data -Recurse -Force` és `Remove-Item $flag`, ahol `$data` = `<exe mappája>\Data`, `$flag` = `<exe mappája>\portable.flag`.
- **Élő próba:** a kiadott portable ZIP-et kibontottam, és létrehoztam benne egy `Data\Captures\holiday.png` fájlt (ez szimulálja a felhasználó adatát). Utána lefuttattam rajta az 1.4.0-s `smoke-viewer.ps1`-et. Eredmény: PASS, de **a `holiday.png` és az egész `Data` mappa törlődött, és a `portable.flag` is eltűnt**. A program a következő indításkor már nem portable módban fut, hanem a felhasználó saját profiljában lévő beállításokat használja.
- **Miért számít:** a scriptek `-Exe` paramétert kapnak. Ha valaki egy USB-n lévő vagy kibontott valódi SlipTöff-öt tesztel velük, ez reális veszély.
- **Javítás (patch):** új `scripts\smoke-guard.ps1` (`Assert-SmokeTarget`), amit mind a 11 script a `$data`/`$flag` sor után betölt.
  - Ha a `Data` mappa létezik, és nem füstteszt hozta létre (a `.smoke-data` jelölőfájl az exe mellett), a script **semmit sem módosít**: „REFUSED” üzenettel, 2-es kóddal leáll. Felülbírálni a `SLIPTOFF_SMOKE_FORCE=1` beállítással lehet.
  - A `portable.flag` fájlt a script csak akkor törli, ha ő hozta létre.
- **A patch ellenőrzése:**
  - „valódi” portable mappán: REFUSED, a felhasználó fájlja és a `portable.flag` megmaradt;
  - friss kibontáson: a smoke-viewer és a smoke-shell PASS, a `portable.flag` megmaradt;
  - egy megszakított futás után maradt `Data` mappával is fut;
  - a `git apply --check` a jelenlegi fára hiba nélkül lefut.

## Javaslat
1. Az `audit-patches/audit-1.4.0-smoke-guard.patch` beolvasztása.
2. A #2, #5, #11, #12 és #15 hiányzó részeinek pótlása, vagy a 08-as dokumentum állapotsorának pontosítása.
3. A gépszintű telepítés és a nyomtató élő próbája (`scripts\test-admin.ps1`) továbbra is Andorra vár.
