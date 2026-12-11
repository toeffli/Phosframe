# SlipTöff 1.9.3: végső ellenőrzés a kész csomagon

Dátum: 2026-12-06
Alap: a kiadott, aláírt 1.9.3 (`dist\1.9.3`), installerrel. A forráskódot nem módosítottam.

## Eredmény

**Az 1.9.3 kiadható.** Egyik ablakméretben, nyelvben és oldalon sem találtam kilógó, levágott vagy rossz helyen lévő gombot vagy szöveget.

| Ellenőrzés | Eredmény |
|---|---|
| SHA256SUMS | 3/3 egyezik (exe, Setup, Portable ZIP) |
| Aláírás | exe és Setup: `5039…C865`, időbélyeggel, termékverzió 1.9.3 (ugyanaz a saját tanúsítvány, mint eddig) |
| Portable ZIP | az exe hash-e egyezik a dist exe-vel |
| Füsttesztek a kiadott exe-vel | **12/12 PASS**, első futásra: capture, features, hotkeys, library, print, recovery, scroll, shell, steps, video, viewer, és a setup (telepítés, frissítés futó program mellett, eltávolítás, újratelepítés, eltávolítás adattörléssel) |

## Megjelenés: 81 képernyőkép + kompakt sáv

9 oldalállapot × 3 nyelv (HU, EN, DE) × 3 ablakméret:

- **Oldalállapotok:**
  - Rögzítés
  - Szerkesztő mintaképpel
  - Könyvtár
  - Videó
  - Videószerkesztő betöltött MP4-gyel
  - Lépésrögzítő 3 lépéssel
  - Üres Lépésrögzítő
  - Képnézegető
  - Beállítások
- **Ablakméretek:**
  - a legkisebb megengedett, 900×560;
  - normál, 1440×900;
  - teljes képernyő, 2560×1380 fizikai pont.

| Terület | Amit láttam |
|---|---|
| Kis ablak | A Videó és a Lépésrögzítő figyelmeztetése és gombsora tördel, semmi nem lóg ki jobbra. A kétoszlopos panelek az ablakon belül maradnak. A szerkesztő jobb oldali paneljén mindhárom fül olvasható (pl. EIGENSCHAFTEN · OBJEKTE · BILD). |
| Normál méret | Minden oldal rendezett. A Beállítások panelei egyforma szélesek, az útvonalakban az utolsó mappa látszik. |
| Teljes képernyő | A videószerkesztő előnézete középen van, csíkozás nélkül. A szerkesztő vászna és a Lépésrögzítő képei csíkozás nélkül látszanak. |
| Kompakt sáv | HU/EN/DE: 567×60 pont, minden gomb a sávon belül van: profil, 7 rögzítési mód, utolsó kép bélyegképe, „…” menü, visszaállítás. |
| Gombok | Az elsődleges zöld gombokon sötét a felirat, mint az ikon. A letiltott gombok halványak. |

## Korlátok

- A görgethető oldalaknak csak a látható részét fényképeztem. A görgetés meglétét korábban a UI Automation listája igazolta.
- A világos témát ebben a körben nem fotóztam végig, mert a 1.9.2-es körben már átnéztem. Az új színeit teszt ellenőrzi.
