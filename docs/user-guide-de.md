# Phosframe – Benutzerhandbuch

Phosframe ist ein Werkzeug für Bildschirmaufnahmen, Bildbearbeitung und Dokumentation unter Windows 11. Alles geschieht lokal auf Ihrem Rechner: kein Konto, kein Abo, keine Telemetrie, keine eingebaute generative KI. Es wird nichts hochgeladen, außer Sie senden es selbst.

> **Früher SlipTöff (bis 1.9.8).** Beim ersten Start übernimmt Phosframe die Einstellungen und die Bibliothek von SlipTöff, und das Installationsprogramm entfernt das alte Programm. `.sliptoff`-Projekte und `.slipguide`-Anleitungen lassen sich weiterhin über „Öffnen“ laden (nicht mehr per Doppelklick); beim Speichern werden sie im Phosframe-Format geschrieben und lassen sich danach mit SlipTöff 1.9.8 nicht mehr öffnen. Bei der **portablen** Version den Ordner `Data` von Hand aus dem alten in den neuen Ordner kopieren.

## 1. Installation

### Mit dem Setup (`Phosframe_Setup.exe`)
1. Starten Sie das Setup. Die Sprache folgt Windows (Ungarisch, Englisch, Deutsch) und lässt sich oben rechts umstellen.
2. **Speicherort**: „Nur für mich“ (ohne Administratorrechte, im Benutzerordner) oder „Für alle Benutzer“ (Programme; Windows fragt nach Administratorrechten). Der Ordner ist änderbar.
3. **Optionen**: Startmenü (immer), Desktopsymbol, Start mit Windows (im Infobereich, ohne Fenster), `.phosframe`/`.phosguide`-Dateien mit Phosframe öffnen. Bei „Für alle Benutzer“ zusätzlich: virtueller Drucker „Phosframe Printer“ und das ungarische OCR-Paket über Windows Update.
4. **Aktualisieren**: Führen Sie das neue Setup genauso aus. Es bittet ein laufendes Phosframe, sich zu beenden. Einstellungen, Bibliothek und Aufnahmen bleiben erhalten. Schlägt der Austausch fehl, wird die vorherige Version wiederhergestellt.

Das Setup benötigt weder Visual C++ noch eine andere Laufzeitumgebung.

### Portabel (`Phosframe_Portable_x64_<Version>.zip`)
Entpacken Sie das Archiv an einem beliebigen Ort, auch auf einen USB-Stick, und starten Sie `Phosframe.exe`. Wegen der Datei `portable.flag` bleiben alle Daten im Ordner `Data\` neben dem Programm. Es gibt keine Registry-Einträge, keine Dateitypen und keinen Autostart.

### Unbeaufsichtigte Installation (Administratoren)
```
Phosframe_Setup.exe --silent [--per-user | --per-machine] [--dir "C:\Pfad\Phosframe"] [--tasks assoc,desktop,autostart,printer,ocr] [--lang hu|en|de]
```
`/S` und `/VERYSILENT` funktionieren ebenfalls. Ohne `--tasks` werden nur die Dateitypen registriert.
Exitcodes: 0 = OK, 1 = Fehler, 2 = abgebrochen, 3 = Administratorrechte verweigert, 4 = Phosframe läuft noch, 5 = beschädigtes Setup, 6 = der Ordner kann nicht verwendet werden (nicht leer und kein früherer Phosframe-Ordner, oder eine Installation für alle Benutzer außerhalb von „Programme“).

### Deinstallation
Einstellungen → Apps → Phosframe → Deinstallieren. Sie wählen, ob die Benutzerdaten (Einstellungen, Bibliotheksdatenbank, Protokolle) erhalten bleiben. Aufgenommene Bilder und Videos bleiben immer in ihren Ordnern.
Unbeaufsichtigt: `uninstall.exe --uninstall --silent [--purge]`.

## 2. Erster Start

Phosframe läuft auch im Infobereich. Das Schließen des Fensters blendet es nur aus; beenden können Sie es über das Menü des Infobereich-Symbols. Sprache, Design (dunkel/hell), Animationen, Leuchteffekt, AS/400-Pixelsymbole und CRT-Effekt finden Sie unter **Einstellungen**.

## 3. Aufnehmen

| Modus | Standard-Tastenkürzel |
|---|---|
| Bereich (mit Fenster- und Objekterkennung) | `Druck` |
| Vollbild (Monitor unter dem Mauszeiger) | `Strg+Druck` |
| Aktives Fenster | `Umschalt+Druck` |
| Letzten Bereich wiederholen | `Strg+Umschalt+Druck` |
| Videoaufnahme starten/beenden | `Strg+Umschalt+R` |

Die Tastenkürzel sind in den Einstellungen änderbar. Phosframe meldet, wenn ein anderes Programm ein Kürzel bereits belegt.

- **Bereich**: Ziehen Sie einen Bereich auf, oder klicken Sie auf das Fenster bzw. Element (Schaltfläche, Bereich) unter dem Mauszeiger. Mit `Umschalt` wählen Sie mehrere Bereiche, feste Größen sind möglich, `Esc` bricht ab.
- **Scrollende Aufnahme**: für lange Seiten und Listen. Phosframe scrollt und fügt die Bilder zusammen; feststehende Kopf- und Fußzeilen erscheinen nur einmal.
- **Menüs**: Geöffnete Kontextmenüs lassen sich ebenfalls aufnehmen.
- **Verzögerung, Serien, Profile**: auf der Seite „Aufnahme“. Profile sind gespeicherte Modi mit eigenen Optionen und Tastenkürzel.
- **Schwebende Leiste**: eine Schnellaufnahme-Leiste, die immer im Vordergrund bleibt (Einstellungen).
- **Druckeraufnahme**: Drucken Sie aus einem beliebigen Programm auf „Phosframe Printer“, die Seiten kommen als Bilder an. Den Drucker richten Sie im Setup oder in den Einstellungen ein (Administratorrechte).

Nach einer Aufnahme öffnet sich das Bild im Editor. Je nach Einstellung wird es auch in die Zwischenablage kopiert und im Screenshot-Ordner gespeichert.

## 4. Bildeditor

Werkzeuge (Kürzel in Klammern): Auswahl (V), intelligent verschieben (Q), Pfeil (A), Linie (L), Rechteck (R), Ellipse (E), Text (T), Sprechblase (K), Schrittnummer (S), Stempel (G), Textmarker (H), Lupe (M), Verpixeln (P), Weichzeichnen (B), Schwärzen (X), Pipette (I), Zuschneiden (C).

- Objekte bleiben bearbeitbar. Sie lassen sich gruppieren, anordnen und ausrichten, Stile können als Schnellstile gespeichert werden. Rückgängig und Wiederholen mit `Strg+Z` und `Strg+Y`; der Verlauf steht rechts.
- **Bildbereich**:
  - Drehen, Spiegeln, Größe ändern, Rahmen, Schatten, Abrisskante, Farbkorrektur, Aufnahmeinfos;
  - **Texterkennung (OCR)**: Text kopieren, bearbeitbar machen, personenbezogene Daten mit einem Klick schwärzen (E-Mail, Telefon, IBAN, Kartennummer, IP, URL, eigene Muster);
  - **Hintergrund entfernen**;
  - **Bildbearbeitung**: automatisch zuschneiden, vereinfachen, intelligent verschieben;
  - **Bilder kombinieren**: aus einer Datei oder der Zwischenablage, mit Überlappung zusammenfügen.
- **Intelligent verschieben** (Q): Klicken Sie auf eine Schaltfläche, ein Symbol oder einen Text, und es wird zu einem verschiebbaren Bild. Die Lücke wird aus der Umgebung gefüllt. Durch Ziehen wählen Sie stattdessen ein Rechteck.
- **Vereinfachen**: macht aus dem Screenshot einfache Kästen und Textbalken, für Dokumentationen, in denen Details keine Rolle spielen. Das Ergebnis ist eine bearbeitbare Objektgruppe.
- **Speichern**: als Projekt (`.phosframe`, später bearbeitbar), Export als PNG, JPEG, BMP, TIFF, WebP, GIF, AVIF, HEIC (mit der Windows-HEVC-Erweiterung) oder PDF, Kopieren, oder Ziehen in ein anderes Programm.
- **Senden**:
  - an Word, PowerPoint oder Outlook (nur Desktop-Office);
  - Windows-Teilen (Teams, Mail, Nahfreigabe);
  - Cloud-Ordner (OneDrive, Dropbox, Google Drive, iCloud);
  - eine eigenständige HTML-Seite.
- Nach einem Absturz bietet Phosframe an, unfertige Arbeit wiederherzustellen.

### Neue Werkzeuge und Funktionen (1.2.0)
- **Freihandstift** (D), **Radierer** (U), **gebogener Pfeil** (J), **Lineal** (Y: Abstand in Pixeln, Δx/Δy, Winkel). Schrittnummern auch als Buchstaben oder römische Zahlen.
- **Verschönern** (Bild-Bereich): Hintergrund, Rand, Schatten, abgerundete Ecken und optional 16:9 oder quadratisch mit einem Klick.
- **QR-Codes lesen** im Bild (Link öffnen oder Text kopieren).
- **Anheften**: das Bild bleibt als Fenster immer im Vordergrund. Im Rechtsklickmenü wird es **durchklickbar**: Klicks gehen an das Fenster darunter; mit gedrückter Strg+Umschalt lässt es sich wieder greifen.
- **Lineal beim Auswählen**: **M** in der Aufnahmeoberfläche misst Abstände in Pixeln auf dem eingefrorenen Bildschirm; M oder Esc führt zurück zur Auswahl. Die Farbpipette kopiert als HEX, RGB oder HSL (Einstellungen → Funktionen).
- **Aus der Zwischenablage öffnen**: `Strg+V` im Hauptfenster; im Explorer „Mit Phosframe bearbeiten“ bei Bildern.
- **Farbpipette** (`Strg+Alt+C`), **Schnellfenster** nach der Aufnahme (kopieren, speichern, bearbeiten, anheften, herausziehen), **Dateinamen-Vorlagen** (z. B. `{app}_{date}_{counter}`, Unterordner `{year}-{month}`), **HDR-korrekte** Aufnahmen und **Ausblenden der Desktopsymbole** während der Aufnahme.

Alle diese Funktionen lassen sich unter Einstellungen → **Funktionen** ein- und ausschalten.

## 4a. Bildbetrachter

Phosframe ist auch ein Bildbetrachter (Einstellungen → Funktionen → Bildbetrachter). Ein doppelt angeklicktes Bild öffnet sich hier, zusammen mit den anderen Bildern seines Ordners.

- **Blättern:** ← → (oder Leertaste), Pos1/Ende oder die Miniaturleiste (T).
- **Zoom:** Mausrad (um den Mauszeiger), Ziehen verschiebt, 0 = anpassen, 1 = 100 %, Doppelklick wechselt zwischen beiden.
- **Vollbild:** F11 oder Enter, beenden mit Esc. **Diashow:** S (Zeit pro Bild in den Einstellungen).
- **Drehen, Spiegeln:** R / L, H / V. Über das Menü „⋯“ wird es ohne Qualitätsverlust in der Datei gespeichert: bei JPEG ändert sich nur die Ausrichtungsangabe, ein unbewegtes PNG (ohne EXIF) erhält dieselben Pixel mit allen Zusatzdaten (Text, Auflösung, Farbprofil). Andere Formate lassen sich so nicht speichern; sie werden aus dem Editor exportiert.
- **Details und EXIF:** I. **In den Papierkorb:** Entf (mit Rückfrage; auf Laufwerken ohne Papierkorb wird vor dem endgültigen Löschen eigens gefragt), **umbenennen:** F2, in Ordner kopieren oder verschieben, im Ordner anzeigen, **in die Zwischenablage:** Strg+C, **bearbeiten:** E.
- **Formate:** PNG, JPEG, GIF (animiert), BMP, TIFF, WebP, ICO, TGA, QOI, HDR; mit Windows-Erweiterungen HEIC, AVIF, JPEG XR, JPEG XL, DDS und RAW.
- **Standard-Bildbetrachter:** Einstellungen → Funktionen → „Als Bildbetrachter eintragen“, dann „Als Standard festlegen…“. In den Windows-Einstellungen Phosframe für die gewünschten Dateitypen auswählen. „Mit Phosframe bearbeiten“ im Explorer öffnet weiterhin den Editor.

## 4b. Kompaktleiste
Das Hauptfenster lässt sich zu einer schmalen, immer obenliegenden Leiste einklappen: Leisten-Schaltfläche in der Titelleiste oder **Strg+Alt+B**. Schaltflächen und Reihenfolge werden unter Einstellungen → Funktionen → Kompaktleiste gewählt; was nicht passt, steht im Menü „…“. Am Griff verschieben; sie rastet an Bildschirmrändern ein und merkt sich ihre Position je Monitor. Während der Aufnahme zeigt sie Zeit, Pause, Stopp und das Mikrofon (Klick schaltet stumm), bei der Schrittaufzeichnung die Schrittzahl. Sie erscheint nie auf Aufnahmen. Zurück zum vollständigen Fenster: ⤢, Doppelklick auf den Griff oder erneut Strg+Alt+B. **Profile** (Bilder, Video, Dokumentieren, eigene) wechseln mit dem Buchstaben am linken Ende. Wählbar sind Schaltflächengröße, Beschriftungen, Verblassen ohne Maus, Ausblenden bei Vollbildprogrammen und eine Miniatur der letzten Aufnahme am Ende (Klick: Editor, Ziehen: in ein anderes Programm).

**Windows-Taskleiste:** Mit der Maus über der Phosframe-Taskleistenschaltfläche erscheinen unter der Vorschau bis zu 7 Aufnahmeschaltflächen; das Rechtsklickmenü (Sprungliste) bietet die Aufnahmemodi, auch wenn Phosframe nicht läuft. Während der Aufnahme erscheint ein Punkt auf der Schaltfläche, beim Exportieren ein Fortschrittsbalken. Alle drei lassen sich in den Kompaktleisten-Einstellungen abschalten.

Das **Infobereichssymbol** zeigt während der Aufnahme einen roten, in der Pause einen gelben Punkt; die Aktion für Links-, Mittel- und Doppelklick ist wählbar. Windows 11 versteckt neue Symbole unter ^: auf die Taskleiste ziehen, damit es sichtbar bleibt.

### Bedienoberfläche (1.9)
Phosframe merkt sich Größe und Position des Fensters. Jede Schaltfläche ist mit Tab erreichbar und mit Enter oder Leertaste bedienbar. Eine Fehlermeldung bleibt, bis Sie sie schließen, und lässt sich mit „Kopieren“ übernehmen. Die selten genutzten Werkzeuge des Editors liegen unter „…“, die Formate der Schrittaufzeichnung im Menü „Exportieren ▾“; beides lässt sich unter Funktionen abschalten.

## 5. Bibliothek

Jede gespeicherte Aufnahme erscheint in der Bibliothek. Die Suche umfasst Titel, Anwendung, Schlagwörter und den in den Bildern erkannten Text. Sie können nach Typ, Anwendung und Zeitraum filtern, Favoriten markieren und Sammlungen anlegen. Mehrere Elemente lassen sich auf einmal bearbeiten: personenbezogene Daten schwärzen, exportieren.

## 6. Video

- **Aufnahme**: Bereich, Fenster oder Vollbild. Wählbar sind Bildrate, Qualität, H.264 oder HEVC, Systemton und Mikrofon, Mauszeiger-Hervorhebung, Klickanimation und das Webcam-Bild im Bild (Kreis oder Rechteck, Greenscreen-Entfernung).
- Während der Aufnahme sind ein roter Rahmen und eine Steuerleiste zu sehen; beide erscheinen nicht im Video. Pausierte Teile fehlen im Video, und Sie können während der Aufnahme auf den Bildschirm zeichnen.
- **Editor**: Schneiden, Teilen, Zusammenfügen, Zoom (manuell oder automatisch aus den Klicks), Untertitel (eingebrannt oder als SRT), Kapitelmarken, Rauschunterdrückung.
- **Absturzsichere Aufnahme**: die Aufnahme wird in Teilen geschrieben; nach einem Absturz oder Stromausfall bietet die Video-Seite an, sie wiederherzustellen. **Tasten im Video**: Tastenkürzel (z. B. Strg+C, Enter) werden unten eingeblendet; normales Tippen erscheint nie.
- **Export**: MP4, GIF oder das aktuelle Einzelbild als Bild. Aus Bildern mit Sprachaufnahme lassen sich ebenfalls Videos erstellen.

## 7. Schrittaufzeichnung (Anleitungen)

1. **Schrittaufzeichnung starten**: Das Phosframe-Fenster wird ausgeblendet, oben erscheint eine kleine Leiste.
2. Führen Sie den Vorgang aus. Jeder Links- oder Rechtsklick wird zu einem Schritt, mit Screenshot und einem Text, der aus dem Namen des angeklickten Elements vorgeschlagen wird. „Jetzt einen Schritt hinzufügen“ nimmt einen Schritt ohne Klick auf. Klicks auf die Leiste werden ignoriert.
   Phosframe verfolgt auch die Tastatur. Eingegebener Text wird dem Feld zugeordnet, in das er getippt wurde; Eingaben in Kennwortfelder werden nie aufgezeichnet. Tastenkürzel (z. B. Strg+S) werden eigene Schritte, die Sätze richten sich nach dem Elementtyp und nennen das Fenster. Schrittbilder zeigen standardmäßig nur das verwendete Fenster (Dokument → Schalter).
3. Nach **Fertig** können Sie die Reihenfolge ändern sowie Text und Bild jedes Schritts bearbeiten. Ein Bild lässt sich im Bildeditor bearbeiten und danach in den Schritt übernehmen.
4. In den Dokumenteinstellungen legen Sie Titel, Einleitung, Vorlage (Klassisch, Kompakt, Corporate Design), Firmenname, Markenfarbe, Logo und die Klickmarkierung fest.
5. **Export**: PDF, Word (DOCX), HTML, Markdown, PowerPoint (PPTX), TXT, animiertes GIF oder kurzes MP4-Video (3 s pro Schritt). Anleitungen werden als `.phosguide`-Datei gespeichert.
   - **Tipp / Achtung / Hinweis**: ein Block, der in den Schrittdetails gewählt wird und in jedem Export als hervorgehobenes Feld unter dem Schritt erscheint.
   - **Handbuch…**: fügt mehrere gespeicherte Anleitungen zu einem Dokument zusammen. Jede Anleitung wird ein Kapitel, am Anfang steht ein Inhaltsverzeichnis (im PDF mit Seitenzahlen). Die Kapiteltitel lassen sich in den Dokumenteinstellungen ändern.
   - Während der Aufnahme kann über die Leiste der **letzte Schritt verworfen** werden, z. B. nach einem Fehlklick.
6. **Textprotokoll**: Jede Aufnahme erzeugt im Exportordner eine `.txt`-Datei mit Uhrzeit, Maustaste, Anwendung und Fenster, angeklicktem Element, Position und Schritttext für jeden Klick. Bei Videoaufnahmen liegt sie neben dem Video, mit gleichem Namen.

## 8. Datenschutz

- Die gesamte Verarbeitung erfolgt lokal: OCR (Windows), Text- und Objekterkennung, Videokodierung.
- Daten verlassen den Rechner nur, wenn Sie sie senden, etwa an Teams über Windows-Teilen oder in einen Cloud-Ordner, den das Programm des Anbieters synchronisiert.
- Ein roter Rahmen zeigt an, dass der Bildschirm aufgenommen wird.
- Schwärzungen sind endgültig: Beim Export werden die Pixel des geschwärzten Bereichs überschrieben, nicht nur abgedeckt.
- **Tastatur:** Während einer Videoaufnahme wird die Tastatur nicht beobachtet. Das Textprotokoll neben dem Video enthält nur Mausklicks und lässt sich abschalten (Einstellungen → Funktionen → Textprotokoll Klick für Klick).
- **Schrittaufzeichnung:** Eingegebener Text kommt nur in die Schritte, wenn dies eingeschaltet ist (die Leiste zeigt dann „EINGABE“). Aus Kennwortfeldern, Konsolenfenstern (ssh, sudo, PowerShell …) und Feldern, deren Name auf ein Kennwort oder eine PIN hinweist, wird nie Text aufgezeichnet; im Zweifel wird nichts aufgezeichnet. Kartennummern und IBANs werden maskiert.

## 9. Fehlerbehebung

- **OCR-Sprache**: Einstellungen → Sprache der Texterkennung: Automatisch (bestes Ergebnis der installierten ungarischen, deutschen und englischen Pakete) oder eine feste Sprache. Fehlende Pakete lassen sich in den Einstellungen installieren.
- **Ungarischer Text wird nicht erkannt**: Windows benötigt sein ungarisches OCR-Paket. Installieren Sie es im Setup („Für alle Benutzer“) oder in einer Administrator-PowerShell: `Add-WindowsCapability -Online -Name "Language.OCR~~~hu-HU~0.0.1.0"`.
- **Kein HEIC-Export**: Installieren Sie „HEVC-Videoerweiterungen“ aus dem Microsoft Store, oder verwenden Sie stattdessen AVIF.
- **Darstellungsprobleme**: Einstellungen → Renderer: OpenGL oder DirectX 12, danach neu starten.
- **Protokolle**: `%LOCALAPPDATA%\Phosframe\logs`; das Setup schreibt nach `%TEMP%\Phosframe_Setup.log`.
- **Speicherort der Daten**: Einstellungen in `%APPDATA%\Phosframe\settings.toml`, Bibliothek und Protokolle in `%LOCALAPPDATA%\Phosframe`. Im portablen Modus liegt alles in `Data\`.
