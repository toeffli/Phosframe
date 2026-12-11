# SlipTöff 1.9.5: kézi tesztlista

Azokhoz a javításokhoz, amelyeket az audit gépén (egy monitor, 125%) nem lehetett kipróbálni. Egy kör nagyjából 20 perc. Ha valami nem a „Várt” szerint megy, írd mellé, mit láttál; egy képernyőkép sokat segít.

**Előkészítés:** a telepített vagy a portable 1.9.5 fusson. Beállítások: kompakt sáv be, AS/400 ikonok mindegy.

## 1. Vegyes DPI (P1) — két monitor kell, eltérő skálával

Például laptop 150% + külső monitor 100%. Windows: Gépház → Kijelző → Méretezés.

| # | Lépés | Várt | OK? |
|---|---|---|---|
| 1.1 | Húzd a kompakt sávot a **másodlagos** monitor jobb szélére, és nyisd meg a „…” menüt | A menü teljesen azon a monitoron nyílik, nem lóg ki, nem ugrik át a másikra | |
| 1.2 | Ugyanez a monitor **alsó** szélénél | A menü a sáv fölé nyílik, teljesen látszik | |
| 1.3 | Tűzz ki egy képet (Pin) a másodlagos monitor jobb alsó sarkában, a kurzor a sarokban | A kitűzött kép a monitoron belül jelenik meg | |
| 1.4 | Jobb klikk a kitűzött képen | A pinmenü a képernyőn belül, olvasható betűmérettel nyílik | |
| 1.5 | Húzd a sávot a két monitor között oda-vissza | A sáv mérete és ikonjai mindkét monitoron rendben vannak (nem elmosódott, nem kétszeres) | |
| 1.6 | Profilmenü (sáv → profilváltás), sok vagy hosszú nevű profillal | A lista görgethető, a hosszú nevek „…”-ra végződnek, a teljes név tooltipben | |

## 2. Saját ablakok kizárása felvétel közben (P1)

| # | Lépés | Várt | OK? |
|---|---|---|---|
| 2.1 | Indíts videófelvételt a teljes képernyőre; közben nyisd meg a sáv „…” menüjét, majd csukd be | A kész videóban **nem** látszik a menü egyetlen képkockán sem | |
| 2.2 | Felvétel közben jobb klikk egy kitűzött képen (pinmenü) | A pinmenü nem kerül a videóba | |
| 2.3 | Felvétel közben a sáv és a REC-keret | A felvételen nem látszanak | |
| 2.4 | A videót lassítva (képkockánként) nézd át a menünyitás körül | Az első megjelenő képkockán sincs menü | |

## 3. Tálca és tray (P2)

| # | Lépés | Várt | OK? |
|---|---|---|---|
| 3.1 | Állítsd az AS/400 ikonokat be, majd ki, és nézd a tálcagomb előnézetének gombjait (egérrel a tálcaikon fölé) | Az ikonok azonnal a választott készletre váltanak | |
| 3.2 | Indítsd újra az Explorert (Feladatkezelő → Windows Intéző → Újraindítás) | A tálcagomb, az előnézet gombjai és a tray ikon visszajönnek, kattinthatók | |
| 3.3 | Felvétel közben, majd utána nézd a tálcaikont | Felvétel közben piros pont, utána eltűnik | |

## 4. Vágólap (P2)

| # | Lépés | Várt | OK? |
|---|---|---|---|
| 4.1 | Az Intézőben jelölj ki 2-3 fájlt, Ctrl+C; a SlipTöffben „Kép a vágólapról” | A SlipTöff jelzi, hogy nincs kép; utána az Intézőben Ctrl+V-vel a fájlok még beilleszthetők | |
| 4.2 | Wordben jelölj ki formázott szöveget képpel, Ctrl+C; SlipTöff „Kép a vágólapról”; vissza Wordbe Ctrl+V | A Word-beillesztés változatlan (formázással) | |

## 5. Videószerkesztő kis ablakban (P2)

| # | Lépés | Várt | OK? |
|---|---|---|---|
| 5.1 | Állítsd a SlipTöff ablakát kicsire (~900×560), nyiss meg egy videót a szerkesztőben | Az „Exportálás MP4-be…” gomb látszik, **egérrel** kattintható, megnyitja a mentést | |
| 5.2 | Ugyanez németül és 150%-os skálán | Ugyanígy | |

## Visszajelzés

Elég a hibás sorok száma és egy mondat, mit láttál, például: „1.4: a pinmenü a másik monitoron nyílt”.
