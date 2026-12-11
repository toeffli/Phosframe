# 06 – Fejlesztési ütemterv

Minden mérföldkő végén: működő, telepíthető build, automatikus tesztek, kézi ellenőrzőlista, CHANGELOG-bejegyzés. Funkciót csak ellenőrzés után jelölünk késznek.
Becslés: egy fejlesztő (Claude) munkamenetekben; a sorrend kötött, az időtartam tájékoztató.

| M | Tartalom | Kész, ha… |
|---|---|---|
| **M0 – Alap** | Workspace, design system crate, i18n, beállítások (TOML), naplózás, egyedi ablakkeret, navigáció, tray, egypéldányos futás, RAM-optimalizálás (cél < 120 MB) | Az app elindul, nyelv/téma vált, tray működik, mért erőforrás a célon belül |
| **M1 – Képrögzítés** | WGC/DXGI backend, régió-overlay minden monitoron (vegyes DPI), ablak/objektum/menü, többterületes, időzített és time-lapse, globális hotkeyek, profilok, lebegő panel, görgetős rögzítés (UIA + szimulált), kurzor-objektum | Automatizált rögzítési tesztek 1 és 2 monitoron, görgetés 3 alkalmazáson (böngésző, Explorer, Word) |
| **M2 – Szerkesztő** | Teljes objektumkészlet, rétegek, csoportosítás, igazítás, stílusok/témák, crop/resize/rotate, effektek, végleges kitakarás, `.phosframe` formátum, renderelő + minden képformátum exportja, vágólap | Export pixel-tesztek (kitakarás nem visszaállítható), formátumonkénti round-trip teszt |
| **M3 – Könyvtár + OCR** | SQLite + FTS5, autosave, helyreállítás, címkék/gyűjtemények/kedvencek, szűrők, OCR (HU/EN/DE), érzékenyadat-szabályok + batch kitakarás, háttér-eltávolítás, batch feldolgozás, drag-and-drop, .snagx vizsgálat | 10 000 elemes könyvtár keresése < 100 ms; OCR-pontosság mérése mintakészleten |
| **M4 – Videófelvétel** | MF kódolás (HW + SW tartalék), WASAPI mikrofon + rendszerhang, webkamera, PiP, kurzor/kattintás effektek, rajzolás felvétel közben, rögzítésjelzés | 30 perc 1440p60 felvétel képkockavesztés nélkül, A/V szinkron < 40 ms |
| **M5 – Videószerkesztés** | Vágás, összefűzés, képkocka-export, GIF, zoom (kézi + kattintásalapú), zajszűrés, webkamera-háttér (chroma/statikus), képekből narrált videó, feliratsáv | Export-tesztek, hangminőség-összevetés zajszűrés előtt/után |
| **M6 – Step Recorder + dokumentáció** | Kattintásrögzítés, UIA-leírások, lépésszerkesztő, sablonok, arculat, PDF/DOCX/HTML/MD/PPTX export | 20 lépéses útmutató mind az 5 formátumban, Word/PowerPoint megnyitja hibátlanul |
| **M7 – Fejlett képfeldolgozás** | Smart move, SUI, objektumfelismerés, képillesztés, auto-crop finomítás | Mintakészleten mért eredmények dokumentálva |
| **M8 – Integrációk** | Office COM, Windows Share, Teams (vágólap/Share), szinkronmappák, opcionális OAuth felhőfeltöltés, nyomtató-rögzítés | Integrációs tesztek telepített Office 365-tel |
| **M9 – Installer + kiadás** | Inno Setup installer, portable, frissítés adatvesztés nélkül, silent mód, aláírás-lépés, felhasználói és fejlesztői dokumentáció, licenclista, teljes regressziós teszt | Tiszta Windows 11 VM-en telepítés → használat → frissítés → eltávolítás végigfut |

A prototípusban már meglévő, továbbvihető részek: téma és tokenek, ikonok, logó, i18n-réteg, régió-overlay logika, szerkesztő objektummodell alapja, scripted screenshot-tesztek.

## Ellenőrzési módszer mérföldkövenként

- `cargo test` + `cargo clippy -D warnings` + `cargo deny` (licenc- és sebezhetőség-ellenőrzés)
- Scripted UI-képernyőképek (`PHOSFRAME_SHOT`) – vizuális regresszió
- Rögzítési öntesztek (`PHOSFRAME_AUTOCAPTURE`) – a prototípusban már működik
- Erőforrásmérés (RAM, CPU, indulási idő) minden kiadás előtt, eredmény a `docs/testing.md`-be
