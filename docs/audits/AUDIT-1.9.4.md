# SlipTöff 1.9.4: ellenőrzés (Claude + Codex)

Dátum: 2026-12-07
Alap: az aláírt 1.9.4 (`dist\1.9.4`). A forráskódot nem módosítottam. A javítások egy patchben vannak: `audit-patches\audit-1.9.4.patch`.

## Eredmény

**Az 1.9.4 működik, de egy látható hibája van: bekapcsolt AS/400 pixelikonok mellett a kis ikongombok eltűnnek.** Ez az Objektumok fülön, a videószerkesztőben és minden 22–26 pontos ikongombon jelentkezik. A patch javítja, ezért javaslom, hogy 1.9.5-ként menjen ki, a patch-csel együtt.

| Ellenőrzés | Eredmény |
|---|---|
| SHA256SUMS | 3/3 egyezik |
| Aláírás | exe és Setup: `5039…C865` tanúsítvány, időbélyeggel, verzió 1.9.4 |
| Portable ZIP | az exe hash-e egyezik a dist exe-vel |
| Füsttesztek a kiadott exe-vel | **12/12 PASS**: a 11 smoke-teszt és a setup |
| Képernyőképek | 99 oldalkép: 9 oldal × HU/EN/DE × normál/AS/400; kis ablak (900×560) és teljes képernyő. Ezen felül a kompakt sáv „…” menüje és a kitűzött kép menüje |
| Codex audit | 18 megállapítás (`CODEX-1.9.4.md`). A fontosakat a kódban ellenőriztem |
| Patch | fmt, clippy (`-D warnings`) tiszta, **153 teszt PASS** (152 + 1 új) |

## A smoke-shell bukásainak oka

**A program hibátlan, a teszt fix várakozásai buknak el, ha a gép terhelt.** Ezt mérésekkel igazoltam:

| Futás | Eredeti teszt | Javított teszt |
|---|---|---|
| Csendes gép | 23/25 PASS (a 2 bukás akkor jött, amikor mellette másolás és Codex futott) | 4/4 PASS |
| Mind a 8 mag 100%-on | **1/5 PASS** | **6/6 PASS** |

A konkrét okok:

- **„Főablak látható” bukás.** Terhelés alatt az indulás 6 másodpercig is eltart, a teszt viszont fixen 4 másodpercet vár. Ha ekkor még nincs ablak, a handle 0 marad. Ezzel a későbbi „ablak elrejtve” ellenőrzések tévesen PASS-t adnak.
- **„Második indítás visszahozza az ablakot” bukás.** Fix 2 másodperces várakozás volt, lekérdezés helyett.
- **„Tálcagomb-kattintás” bukás.** A teszt újrakattintott, ha 4 másodpercen belül nem látta az eredményt. A 4-es gomb (lépésrögzítés) be/ki kapcsoló, így a második kattintás visszacsinálta az elsőt; a terheléses naplókban látszanak a dupla `ThumbButton(4)` sorok. A teszt ráadásul a régi naplósorokat is elfogadta.
- **„Idle CPU” bukás.** Egyetlen 8 másodperces minta volt. Egy egyszeri esemény (a tálca újraépíti a gombjait) elég volt a bukáshoz. Folyamatos újrarajzolást nem találtam: idle-ben 0,00–0,15%.

A javított teszt:

- az ablakra legfeljebb 30 másodpercig vár, a láthatóságot lekérdezéssel ellenőrzi;
- csak akkor kattint újra, ha a program a kattintást nem vette át (nincs új `bar action` sor), és csak a kattintás utáni naplósorokat fogadja el;
- az idle CPU-t három, valódi eltelt idővel számolt mintából méri, és a legkisebbet veszi.

A kódban is volt egy kapcsolódó hiba, amit a Codex talált, és a patch javít. A tálcagomb piros pontjának állapotát a program akkor is elmentette, ha a Windows-hívás nem sikerült. Ilyenkor a pont nem jelent meg, és a program nem is próbálta újra.

## Megállapítások és javítások

### P1: hibás működés (a patch javítja)

1. **AS/400 módban eltűnnek a kis ikonok.**
   - Hol: Objektumok fül (rendezés, csoportosítás, igazítás), videószerkesztő (léptetés, kezdő- és végpont, törlés, bezárás), és minden 22–26 pontos ikongomb.
   - Ok: 100–125%-os skálán egy pixelcella pontosan 1 fizikai pixel. Az egui élsimítása ezt a méretet teljesen elhalványítja.
   - Javítás: a pixelikon egyetlen élsimítás nélküli meshként rajzolódik (`widgets.rs`).
   - Ellenőrizve: a javított buildben mindkét helyen látszanak az ikonok, lásd `audit-1.9.4-as400.png`.
2. **Rétegsorrend-váltáskor rossz objektum marad kijelölve** (Codex, a kódban igazoltam). Több kijelölt objektumnál csak az elsődleges index követte az áthelyezett objektumot. A többi index a szomszédra mutatott, így a következő törlés rossz objektumot törölhetett. Javítás: `move_obj` minden kijelölt indexet átszámol. Új teszt: `reorder_keeps_the_whole_selection_on_its_objects`.
3. **A sáv „…” menüje üres fehér ablak maradt, amíg nem kapott fókuszt.**
   - Megfigyelés: automatizált futásban 900 ms után is fehér volt, a javított buildben kirajzolódik. Kattintással nyitva a fókusz általában megérkezik, ezért ott legfeljebb egy villanás látszik.
   - Javítás: az első másodpercben ismétli a fókuszkérést, és közben rajzol.
   - Mellékhatás: ha a fókusz nem érkezik meg, a menüből kikattintva is bezáródik.
4. **A tálca felvételjelzője elmaradhatott** egy sikertelen Windows-hívás után (lásd fent). Most csak sikeres hívás után rögzül az állapot.

### P2: látható következetlenség

5. **Hosszú profilnév kilógott a menüből.** A menü legfeljebb 440 pont széles, a hosszabb nevet levágta. Most „…”-tal rövidül; a teljes név megmarad akadálymentes névként. (Patch)
6. **Gyorsstílusok „+” gombja.** Glyph-gomb volt, nagyobb a színmintáknál. Most rajzolt ikon, a mintákkal egy magasságban. A **Könyvtár kedvencjelzője** is rajzolt csillag lett, így az AS/400 kapcsoló rá is hat. (Patch)
7. **Nem javítottam, javaslat** (a Codex találta; ellenőriztem, hogy a kódban így van):
   - A „…” menüben a sávon letiltott parancs (pl. „Utolsó terület ismét” előző terület nélkül) aktívnak látszik.
   - A tálca indexkép-gombjai nem váltanak AS/400 ikonra; csak újraindítás után.
   - A forgatás gombokon `⟲`/`⟳` glyph van a fordításban.
   - A Design oldal mintagombjai angol szöveggel vannak.
   - A sávsorrend nyilai kikapcsolt szomszédnál is aktívak.

### P3: megjegyzés

- A kis ablakban (900×560) az Objektumok fül két ikonsora miatt az objektumlistából másfél sor látszik. A lista görgethető, de szűkös.
- Vegyes DPI-jű több monitornál a menü helyét a főablak skálájával számolja a program (Codex). Egy monitoron ez nem jön elő; több monitorral nem tudtam tesztelni.

## A képernyőképekről

- **Rendben:**
  - Normál ikonokkal minden oldal rendben van, HU/EN/DE nyelven, mindhárom méretben.
  - A kompakt sáv menüje a sáv alá nyílik, a képernyőn belül marad, és minden sora olvasható: HU 180, EN 198, DE 210 pont széles.
  - A kitűzött kép menüje kis (160×100-as) képnél is egészben nyílik, a képernyőn belül.
  - A program saját ellenőrzése is `on_screen=true`-t adott.
- **A hiba:** az AS/400 készletben a nagy eszköztár-ikonok rendben voltak, a kis ikongombok eltűntek (P1/1).

## Korlátok

- A menük kattintásos nyitását nem tudtam valódi egérrel kipróbálni, mert a Windows előtérzárja blokkolja a szintetikus kattintást. A menüket a beépített demókkal nyitottam meg.
- Több monitort és vegyes DPI-t nem teszteltem.
- A patchelt buildet képernyőképekkel ellenőriztem (AS/400 ikonok, menük). A javított smoke-shell tesztet a kiadott 1.9.4 exe-vel futtattam. A teljes smoke-sort a patchelt builddel nem futtattam le; ezt a fejlesztési szál a következő build után tegye meg.
