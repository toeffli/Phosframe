# Fejlesztési státusz

Utolsó frissítés: 2026-12-06

| Fázis | Állapot |
|---|---|
| Tervezés (9. pont, 1–7) | ✅ kész |
| Vizuális irány jóváhagyása | ✅ jóváhagyva 2026-12-02 (a CRT guruló zöld sáv eltávolítva) |
| M0 – Alap | ✅ kész (0.1.0) – lásd docs/testing.md |
| M1 – Képrögzítés | ✅ kész (0.2.0); nyitott: menürögzítés kézi tesztje, vegyes DPI-s többmonitoros teszt |
| M2 – Szerkesztő | ✅ kész (0.3.0) |
| M3 – Könyvtár + OCR | ✅ kész (0.4.0); magyar OCR-hez a Windows magyar OCR-csomagja kell |
| M4 – Videófelvétel | ✅ kész (0.5.0); webkamerát élőben nem teszteltem (a gépen csak telefonos virtuális kamera van) |
| M5 – Videószerkesztés | ✅ kész (0.6.0) |
| M6 – Lépésrögzítő + dokumentáció | ✅ kész (0.7.0); DOCX/PPTX Worddel és PowerPointtal megnyitva ellenőrizve |
| M7 – Fejlett képfeldolgozás | ✅ kész (0.8.0); eredmények: docs/testing.md |
| M8 – Integrációk | ✅ kész (0.9.0); nyomtató telepítése (UAC) és Outlook élőben nem futtatva |
| M9 – Installer + kiadás | ✅ kész (1.0.0, javítás: 1.0.1). Saját tanúsítvánnyal aláírva. A gépszintű (UAC) telepítés, a nyomtató és az OCR-csomagok élő tesztje 2026-12-05-én 17/17 PASS (`scripts/test-admin.ps1`, 1.8.1) |
| 1.1.0 – Automatikus útmutató | ✅ kész |
| 2.0.2 – **nyilvánosan kiadva** (github.com/toeffli/Phosframe, v2.0.2, 2026-12-11); átállás SlipTöffről (társítás, beállítások, fájlnév), audit F-1…F-9 | ✅ kész; lásd `docs/testing.md` 2.0.2 |
| 2.0.1 – új ikon (Andor terve), GitHub-borító | ✅ kész; lásd `docs/testing.md` 2.0.1 |
| 2.0.0 – átnevezés Phosframe-re (adatátvétel, régi program eltávolítása, régi fájltípusok olvasása) | ✅ kész; lásd `docs/testing.md` 2.0.0 |
| 1.9.8 – képnézegető: sérült kép állapota, stabil smoke-tesztek (V-02, T-01) | ✅ kész; lásd `docs/testing.md` 1.9.8 |
| 1.9.7 – képnézegető: hibás/eltűnt fájl lapozáskor (U-101, U-102) | ✅ kész; lásd `docs/testing.md` 1.9.7 |
| 1.9.6 – átdolgozott képnézegető (V-01) | ✅ kész; lásd `docs/testing.md` 1.9.6 |
| 1.9.5 – master audit F-01…F-11 | ✅ kész; a csomagok ellenőrzését lásd `audit-patches/master-audit-1.9.4/08_FIX_PLAN.md`; részben igazolt (élőben nem teljesen): F-03 vegyes DPI, F-04 Explorer-újraindítás, F-05, F-08, F-09 fájllistás vágólap, F-11 egeres export |
| 1.9.4 – menük saját ablakban, rajzolt ikonok, AS/400 pixelikonok | ✅ kész; a kompakt sáv és a kitűzött kép menüje élőben tesztelve (HU/EN/DE, vízszintes és függőleges sáv, kis kitűzött kép), az ikonok képernyőképpel ellenőrizve; a függőleges sáv szélesedési hibája javítva |
| 1.9.3 – Codex UI/UX-audit csomag + átnézés (kilógó elemek) | ✅ kész; képernyőképpel ellenőrizve 1093×576, 1440×900 és 2048×1100 ponton, HU/EN/DE, CRT-vel is; az audit élőben a kompakt sávot és a 2560×1380-as teljes méretet is megnézte. Nincs kész: `.small()` és `font::small()` egységesítése, térköz-tokenek (technikai adósság) |
| 1.9.2 – útvonal egyszeri rövidítése, képernyőolvasó-nevek minden oldalon | ✅ kész; UI Automationnel ellenőrizve a Rögzítés, Könyvtár, Videó, Lépésrögzítő és Beállítások oldalon (névtelen mező: 0). A videószerkesztő mezőit élőben nem olvastam ki (betöltött videó kell hozzá), csak a kódot |
| 1.9.1 – az 1.9.0 ellenőrzésének 5 észrevétele + #6, #10 | ✅ kész; a Tab-sorrendet és a képernyőolvasó-neveket UI Automationnel ellenőriztem. a többi oldal mezőinek nevei az 1.9.2-ben |
| 1.9.0 – UI/UX-audit (UIUX-AUDIT-1.8.1.md) mindhárom lépése | ✅ kész; Narratorral és valódi Tab-bejárással nem próbáltam (a fókusz és a nevek kódban és képernyőképen ellenőrizve); a 4K @200% méretet nem futtattam (nincs ilyen monitor) |
| 1.8.1 – auditjavítások (audit-1.8.0.patch) | ✅ kész; az UAC-teszt 17/17 PASS (gépszintű telepítés, nyomtató, OCR-csomagok, eltávolítás). Az első futás 2 nyomtatós hibájának oka a tesztkörnyezet volt (a Claude appból indítva az AppData át van irányítva), a szkript javítva |
| 1.8.0 – tálca: 8. (előnézet-gombok + jump list), 10. (gombállapot) | ✅ kész; a 09-es kutatás jóváhagyott tételei mind elkészültek (a 9. appbar és a C-szint a döntés szerint kimarad); az exportálás haladásjelzője élőben nincs ellenőrizve |
| 1.7.0 – kompakt sáv: 6., 11., 12., 13., 14. | ✅ kész |
| 1.6.0 – kompakt sáv (09-es kutatás 1–5., 7.) | ✅ kész; a tálcaikon kattintásait élőben nem lehetett kipróbálni (szintetikus kattintás a tálcára nem biztonságos); következik: 8 (thumbnail toolbar + jump list), 10, 6, 11, 13, majd 12, 14 |
| 1.5.0 – a backlog hiányzó részei (#2, #5, #11, #12, #15), S1, gyors újraindítás | ✅ kész; #11 csak emlékeztetővel (a Windows nem enged programból „Ne zavarjanak”-ot) |
| 1.4.0 – belső szerkezet, J1 | ✅ kész: `App` 51 mező + 5 állapotcsoport (47 mező); az `app.rs` ~1750 sor (+ 7 oldalmodul). Tálca: a teljes megoldás (renderer nélküli tálcafolyamat) nincs megcsinálva: a gyorsbillentyűs rögzítés késne, ha a GUI-folyamatot csak akkor kellene elindítani |
| 1.3.5 – audit 1.3.4 javításai, tálcás memória, kódszerkezet | ✅ kész. Az app crate szétbontása részben: `app.rs` 5435 → ~1600 sor (7 új modul), az `App` struktúra mezői egyben maradtak. Tálca: munkakészlet ~7 MB, lefoglalt memória ~119 MB (OpenGL; teljes megoldás csak külön, renderer nélküli tálcafolyamattal) |
| 1.3.3 – szigorú engedélylista a forgatás mentéséhez (`AUDIT-1.3.2-ellenorzes.md`) | ✅ kész; az audit lezárva (`AUDIT-1.3.3-ellenorzes.md`). A palettás PNG apróság az 1.3.4-ben javítva. Nyitott: app crate szétbontása, tálcás memória, gépszintű (UAC) élő teszt (`scripts\test-admin.ps1`, Andor) |
| 1.3.2 – mentés minden adattal (`AUDIT-1.3.1-ellenorzes.md`) | ✅ kész |
| 1.3.1 – képnézegető-javítások (`AUDIT-1.3.0-ellenorzes.md` N1–N7) | ✅ kész; a nézegető füsttesztje 5/5 futásban PASS |
| 1.3.0 – képnézegető | ✅ kész, HU/EN/DE, kapcsolható; élőben végigjátszva (`scripts\smoke-viewer.ps1`). A Windows „Alapértelmezett alkalmazások” beállítását a felhasználónak kell elvégeznie (a Windows ezt programnak nem engedi) |
| 1.2.1 – audit-javítások (`AUDIT-1.2.0.md`) | ✅ kész, kivétel: K-7 tálcás memória (renderer leállítása tálcán) és a kódminőségi javaslatok (App szétbontása, unit tesztek az app crate-ben) – külön munka. Élőben a felhasználóra vár: nyomtató-jogosultság, gépszintű telepítés (`scripts\test-admin.ps1`) |
| 1.2.0 – 20 kiegészítő funkció (`docs/08-hianyzo-funkciok.md`) | ✅ kész, HU/EN/DE. A #7, #15, #17 kapcsolója az 1.2.1-ben került be (az 1.2.0-ban hiányzott). A gépszintű (UAC) telepítés élő tesztje továbbra is a `scripts\test-admin.ps1`-re vár |

## Döntések (2026-12-02, felhasználó)
1. Vizuális irány „Phosphor”: elfogadva; a CRT-effekt guruló „frissítési sávja” kikerül.
2. HEIF: HEIC (Windows HEVC-bővítménnyel), különben AVIF tartalék.
3. Mentés: beállítható alapértelmezett mappák (képek, videók, export, könyvtár), helyi mentés az alap; felhőfeltöltés opcionális útvonalként (OAuth) beépíthető.
4. Installer: **saját, SlipTöff-stílusú Rust-telepítő** (az alkalmazással azonos design system), Inno Setup helyett – a több munka elfogadott.
5. Snagit felhő/Camtasia/AI-funkciók: nem kritikusak, de offline alternatívával meg kell próbálni megvalósítani (lásd funkciómátrix ⚠ sorai).
6. CRT-effekt: alapból **bekapcsolva** marad, kikapcsolható.
