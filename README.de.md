# Liboject

> **Auch Browser und Thunderbird portabel?** Dafür gibt es [Portaject](https://github.com/DarkParad0xum/Portaject), LibreOffice ist
> dort mit dabei. Liboject wird weiter gepflegt, für alle, die nur LibreOffice möchten. Ein Umstieg braucht keinen neuen Download:
> `App`, `Profile` und `Liboject.json` in den Ordner `LibreOffice` von Portaject verschieben.

[English](README.md)

Liboject lädt LibreOffice, stellt es nach Wunsch zusammen, startet es portabel und hält es aktuell. Alles bleibt in einem
Ordner: In Windows wird nichts installiert, Adminrechte sind nicht nötig, und der Ordner lässt sich verschieben oder auf einem
USB-Stick mitnehmen.

![Übersicht](docs/screenshots/de/uebersicht.png)

- **Deine Auswahl:** 16 Bestandteile, 123 Sprachen und 57 Wörterbücher lassen sich einzeln an- und abwählen. Wer nichts ändert,
  dem fehlt nichts.
- **Direkt vom Hersteller:** Das Paket kommt von The Document Foundation und wird nur mit passender SHA-256-Prüfsumme verwendet.
- **Sicher ersetzt:** Jede neue Fassung startet einmal zur Probe, bevor sie die alte ersetzt. Klappt das nicht, bleibt die alte.
- **Das Profil gehört dir:** Liboject schreibt nie hinein. Einstellungen, Wörterbücher und Vorlagen überstehen jedes Update.
- **Auf Wunsch auch Vorabversionen:** immer die neueste Version, bei einem Zweig bleiben oder auch Release Candidates.
- **Deutsch und Englisch** in der Oberfläche, helle und dunkle Themes. LibreOffice selbst in jeder Sprache, die es dafür gibt.
- **Kein Beiwerk:** kein Dienst, keine Hintergrundaufgabe, keine Laufzeit vorab.

| | |
| --- | --- |
| ![Fenster Umfang](docs/screenshots/de/umfang.png) | ![Voreinstellungen](docs/screenshots/de/voreinstellungen.png) |
| Auswählen, was installiert wird, mit der Größe jedes Teils | Voreinstellungen, LibreOffice selbst geht vor |
| ![In Windows einbinden](docs/screenshots/de/einbinden.png) | ![Dunkles Theme](docs/screenshots/de/dunkel.png) |
| Verknüpfungen, Dateitypen und Taskleiste, nur auf Wunsch | Dunkles Theme, hier mit einer Vorabversion |

Die Bilder zeigen Beispieldaten.

## Loslegen

Nötig sind Windows 10 oder 11 mit 64 Bit und für die vollständige Auswahl etwa 2,7 GB freier Platz. Jedes
Update braucht kurz noch einmal so viel, weil die neue Fassung neben der alten entsteht.

1. `liboject-<Version>-windows-x64-portable.zip` von der Seite
   [Releases](https://github.com/DarkParad0xum/Liboject/releases) laden und entpacken, etwa nach `D:\`. Darin liegt
   der Ordner `Liboject`. Nicht nach `C:\Program Files`, dort fehlt das Schreibrecht.
2. `Liboject.exe` starten, auf `Installieren` klicken, Umfang wählen und bestätigen. Der Download hat rund 380 MB.
3. Im Fenster starten: `LibreOffice` öffnet das Startcenter, darunter stehen Writer, Calc und die anderen. Oder über die
   Verknüpfungen, die nach der Installation im Ordner `Liboject` liegen.

Die exe ist nicht signiert, deshalb warnt Windows beim ersten Start womöglich. Die Prüfsummen stehen bei jedem Release.

**Liboject selbst aktualisieren:** Gibt es eine neue Version, steht sie beim Start oben im Fenster. `Liboject aktualisieren` lädt das Paket von
GitHub, prüft dessen Echtheit mit einer eigenen Signatur, ersetzt `Liboject.exe` und startet neu. LibreOffice, Profil und Auswahl bleiben
unberührt. Klappt etwas nicht, bleibt die alte Version. Im Menü lässt sich jederzeit suchen und die Suche beim Start abschalten.

![Hinweis auf ein neues Liboject](docs/screenshots/de/neue-version.png)

**Von Hand** geht es weiterhin, bis Version 1.2.1 nur so: `Liboject.exe` durch die aus dem neuen Paket ersetzen. Alles andere bleibt.

## Umfang

| Vorgabe | Auf der Platte | Was fehlt |
| --- | --- | --- |
| Vollständig | etwa 1590 MB | nichts |
| Reduziert | etwa 750 MB | alle Sprachen und Wörterbücher außer deiner und Englisch, weitere Symbolsätze, Hilfsprogramme und Beiwerk |
| Minimal | etwa 620 MB | dazu Python, PDF-Import, Registerkarten, Galerie, Makros und Java, Base, Vorlagen, Erweiterungen, seltene Dateiformate, Einbindung in den Explorer, Farbpaletten |

Von jeder Vorgabe aus lässt sich Einzelnes ändern. Das Fenster erklärt zu jedem Punkt, was dann fehlt.

**Math** lässt keine Vorgabe weg. Ohne Math verlieren Dokumente mit Formeln diese beim Speichern, auch Word-Dateien.

Liboject merkt sich, was fehlen soll, nicht was bleibt. Was eine neue Version von LibreOffice mitbringt, ist also dabei. Wer den
Umfang später ändert, bekommt am Knopf `Neu einrichten`. Das lädt das Paket noch einmal, außer es wurde behalten.

Zwei Haken gehören zu keiner Vorgabe und sind ab Werk aus:

- **Installationsdatei behalten:** Solange die Version gleich bleibt, braucht eine andere Auswahl dann keinen Download. Kommt eine
  neue Version, wird die alte Datei ersetzt.
- **Offline-Hilfe:** legt die Hilfe in deiner Sprache auf die Platte. Sonst öffnet F1 sie im Netz. Ein kleiner Download, auch
  nachträglich.

Unter "Voreinstellungen" lassen sich Tipp des Tages, Willkommensfenster, Spendenhinweise und anderes abschalten, dazu Farben und
Zoom wählen. Ein Haken heißt auch hier: ist an. Das sind nur Vorgaben: Was du in LibreOffice selbst einstellst, geht vor.

## Versionen

- **Immer die neueste:** die neueste fertige Version.
- **Auch Vorabversionen:** zusätzlich Release Candidates, bis die fertige Version da ist. Zum Testen gedacht. Alphas und Betas
  werden nicht angeboten.
- **Bei einem Zweig bleiben,** etwa 26.2: nur Updates innerhalb davon.

Zurück auf eine ältere Version geht auch. Liboject fragt vorher und kopiert das Profil nach `Profile <alte Version>`, denn ein
älteres LibreOffice versteht das Profil eines neueren vielleicht nicht ganz.

## In Windows einbinden

Nach der ersten Installation einmal angeboten, später im Menü. Alles ist freiwillig, gilt nur für dein Benutzerkonto und lässt
sich wieder entfernen:

- Verknüpfungen für alle installierten Programme auf dem Desktop und im Startmenü
- dieselben im Ordner von Liboject. Die legt schon die erste Installation an, ohne Haken verschwinden sie wieder.
- LibreOffice als Möglichkeit für Office-Dokumente. Womit ein Doppelklick öffnet, legst du weiterhin selbst in Windows fest.
- Anheften an die Taskleiste, Windows fragt bei jedem Programm nach

Nach dem Verschieben des Ordners bietet Liboject an, Verknüpfungen und Dateitypen nachzuziehen. Die im Ordner selbst wandern mit.

**Liboject entfernen:** erst unter "In Windows einbinden" alle Haken wegnehmen, dann den Ordner löschen.

**Zwei Kopien,** etwa fertige und Vorabversion: zwei Ordner nehmen, jeder mit eigener `Liboject.exe` und eigenem Profil.
Verknüpfungen und Dateitypen gibt es nur einmal, sie gehören der Kopie, in der zuletzt der Haken gesetzt wurde.

## Was wo liegt

```
Liboject\
├── Liboject.exe
├── LibreOffice.lnk, LibreOffice Writer.lnk und die anderen Verknüpfungen
├── Liboject.json    Auswahl, Aussehen, Fensterplatz
├── App\             LibreOffice, wird bei jedem Update als Ganzes ersetzt
├── Paket\           nur mit "Installationsdatei behalten"
└── Profile\         dein LibreOffice-Profil, nur dieser Ordner gehört in die Sicherung
```

Alle Pfade ergeben sich beim Start aus dem Programmordner, der Laufwerksbuchstabe ist egal.

## Gut zu wissen

- **Außerhalb des Ordners** schreibt Liboject nur, was unter "In Windows einbinden" angehakt ist, und bei einem Absturz einen
  Bericht nach `%LOCALAPPDATA%\Liboject`.
- **Die Updateprüfung von LibreOffice** ist ab Werk aus, das macht Liboject. Sie lässt sich wieder einschalten.
- **Netz:** Es gelten Proxy und Zertifikatsspeicher von Windows. Im Menü lässt sich eine eigene Downloadquelle eintragen.
- **LibreOffice schließen,** bevor aktualisiert wird, sonst bittet Liboject darum.
- **Unterbrochene Installation:** Bricht der Austausch mittendrin ab, stellt Liboject beim nächsten Start den alten Stand her.

## Selbst bauen

Nötig sind Rust (Ziel `x86_64-pc-windows-msvc`), die Visual Studio Build Tools und PowerShell.

```powershell
.\build.ps1
```

Das Ergebnis liegt in `release\<Version>`. Tests: `cargo test`. Tests mit echtem Paket laufen nur auf Wunsch: `LIBOJECT_MSI` auf
eine MSI setzen und `cargo test --release -- --ignored` aufrufen.

## Lizenz und Marken

Liboject steht unter der [MIT-Lizenz](LICENSE), ebenso die Kopie von Frameject. Die Lizenzen der eingebauten Pakete stehen in
[assets/LIZENZEN.txt](assets/LIZENZEN.txt) und im Programm unter "Über Liboject".

LibreOffice ist nicht im Paket enthalten, es steht unter der Mozilla Public License 2.0. LibreOffice ist eine Marke von The
Document Foundation. Liboject stammt nicht von dort und ist nicht mit ihr verbunden.

Nach einer Idee von PorLibOfficeUpd (UndertakerBen) und Holgis Shrink-Skript aus dem Deskmodder-Forum.
