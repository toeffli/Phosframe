# SlipTöff 1.9.8 · végső audit

**Ítélet: kiadható.** Ezt a telepítőt Andor megkaphatja.

Telepítő: `dist\1.9.8\SlipTöff_Setup.exe`. Futtatva 2026-12-08-án 15:03-tól, közben nem futott más teszt- vagy auditpéldány.

## Mi van benne az 1.9.5-höz képest

| Csomag | Tartalom |
|---|---|
| V-01 (1.9.6) | Új képnézegető-felület: csoportosított eszköztár, −/+ és %-menü, lapozónyilak, mentetlen forgatás sávja, Adatok panel, saját állapotsor, „?” súgó, 5 új ikon. Benne a Codex V-101 (100 % 125 %-on), U-103, U-104, U-105, U-106, L-101 javítása. |
| U-101/U-102 (1.9.7) | Hibás vagy eltűnt fájlra lapozva nem marad az előző kép az új név alatt, és nincs végtelen újratöltés. |
| V-02 (1.9.8) | Sérült képnél a képre ható parancsok le vannak tiltva. A smoke-viewer időzítési ingadozása megszűnt. |
| T-01 (1.9.8) | A shell- és setup-smoke saját példánynevet kapott. A korábbi „main window visible” hiba oka az volt, hogy az audit párhuzamosan futott ugyanazon a néven. |

## Eredmények

| Terület | Eredmény |
|---|---|
| Hash | 3/3 egyezik a `SHA256SUMS.txt`-vel. Setup `e67a6c51…f4b2c1`, kiadott exe `74928a60…eec3aa`. Verzió: 1.9.8, fájlverzió 1.9.8. |
| Aláírás | Saját aláírású tanúsítvány időbélyeggel (a Windows „UnknownError”-t ír, ahogy eddig is: ismert, nem hiba). |
| Statikus | fmt, `clippy -D warnings`, `cargo test --workspace`: zöld. i18n: 0 hiányzó kulcs. |
| Smoke | Mind zöld elsőre, újrafuttatás nélkül: capture 12, features 37, hotkeys 2, library 3, print 4, recovery 3, scroll 3, steps 18, video 8, viewer 9, setup 37, shell 5×13. Nincs FLAKY jelölés. |
| Üresjárat | CPU 0–0,29 %. A boot után kb. 2 mp-ig rajzol, utána csend. A Videó lapon 8 mp-ig rajzol, de CPU 0,01 %. |
| Képek | 388 kép készült (alap, AS/400, 900×560, maximalizált, világos, 150 %, funkciók ki/be, CRT, ablakok, HU/EN/DE), mind hibátlanul. Szemmel átnéztem a 900×560-as és a világos kontaktlapot, és a képnézegető minden állapotképét: törést vagy levágást nem találtam. A többi kontaktlap az `out\sheets\` alatt van. |
| Képnézegető | 33 állapotkép HU/EN/DE nyelven, 1440×900 és 900×560 méretben, AS/400-zal is. Az eszköztár sehol nem törik két sorba. A mentetlen forgatás sávja keskeny képen két sorba rendeződik. |
| Sérült kép élőben | A hibaüzenet látszik, a képműveletek le vannak tiltva, 2 hibasor van (az 1.9.5-ben 522 és a rossz kép). |

## Ami nyitva maradt

- **V-102 (P2, kozmetikai):** a Könyvtár „Új gyűjtemény” mezőjének kerete mindkét témában halvány (kontraszt 1,3–1,4:1, cél ≥ 3:1). Működést nem érint. Ha kell, külön csomagban javítom.
- **A Codex teljes 1.9.5-ös auditja** a 2. fázisnál megállt (keretkorlát, december 11-én 6:52-től folytatható). Az eddigi találatai közül a V-102 kivételével mind javítva.
- **Kézi tesztek** (`TESZT-1.9.5-kezi.md`): vegyes DPI két monitoron, rögzítésből kizárás felvétel közben, tálca- és Explorer-újraindítás. Ezek csak valódi gépen ellenőrizhetők, az 1.9.8-ra is érvényesek.

Bizonyítékok: `audit-master\out\` (`00_setup.txt`, `static\`, `smoke\`, `perf\idle.txt`, `shots\`, `sheets\`).
