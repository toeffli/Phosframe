# Audit – Phosframe 2.0.2 (átnevezés SlipTöffről)

**Ítélet: kiadható.** Dátum: 2026-12-11. Csomag: `dist\2.0.2`.

## Ellenőrzés
- Hash 3/3 egyezik (`SHA256SUMS.txt`). Aláíró: `CN=Phosframe (self-signed)`, időbélyeggel (saját tanúsítvány, ezért „UnknownError”, ismert).
- Verzió: 2.0.2 (exe és fájlverzió). ZIP-tartalom tiszta, régi név csak a szándékos helyeken (legacy azonosítók, „step-legacy” szöveg).
- Statikus: fmt, clippy, teszt zöld (184 sikeres, 0 hibás), i18n 0 hiányzó kulcs, HU/EN/DE 855–855–855 sor.
- Smoke (mind elsőre): capture 12, features 37, hotkeys 2, library 3, print 4, recovery 3, scroll 3, steps 18, video 8, viewer 9, setup 37, shell 5×13 – 0 hiba.
- 331 képernyőkép (11 sweep, ablakok, AS/400 ablakok), az összesítő lapokat (alap, 900×560, világos) szemmel átnéztem: hiba nincs, a név mindenhol Phosframe.
- Üresjárat: CPU ≤ 0,33 % (szerkesztő), a többi oldal ≤ 0,12 %.

## Az átnevezés találatai (2.0.0/2.0.1) és állapotuk
| # | Találat | 2.0.2 |
|---|---|---|
| F-1 | `.sliptoff`/`.slipguide` társítás elvész a régi eltávolítóval | **Andor döntése: szándékosan marad így** (a programból megnyithatók) |
| F-2 | A telepítő nem veszi át a régi SlipTöff beállításait | javítva (`ops::legacy_options`, a varázsló kezdőértéke) |
| F-3 | Átvett fájlnévsablon „SlipTöff_{date}_{time}” | javítva (`sanitize`: a régi alapérték az újra vált, saját sablon marad) |
| F-4 | „Phosframe-fel”, „Phosframebe” | javítva („-mel”, „-be”) |
| F-5 | Aláíró CN=SlipTöff | javítva (CN=Phosframe) |
| F-6 | Elavult nevek a dokumentációban | javítva, kivéve: `docs/samples/Anleitung-Beispiel-de.txt:25` még „Erstellt mit SlipTöff” (a minta újragenerálása nyitott, kozmetikai) |
| F-7 | Mentés után a .sliptoff már nem nyílik 1.9.8-ban | info |
| F-8 | library.db fájlonkénti másolása | opcionális, nyitott |
| F-9 | Tesztfutás a valódi profilon | folyamat: a képernyőkép-script hordozható lett |

## Nyitva
- A német mintaútmutató régi felirata (kozmetikai, nem blokkol).
- A Codex független auditja: a keretkorlát december 11-én járt le, külön futtatható.
