# SoundStarter

SoundStarter spielt deinen eigenen Sound, wenn ein Programm startet oder sich schließt:
eine Fanfare für Outlook, ein „Boing“ für Teams, dein Lieblingslied für Photoshop.
Auf Wunsch schaltet es das Programm stumm, solange dein Sound läuft, damit du nur deinen
Sound hörst.

Läuft unter **Windows 10/11**, **macOS 11+** und **Linux** (X11 und Wayland), braucht im
Hintergrund kaum Rechenleistung (eine Prozessliste pro Sekunde, Audiogerät nur offen,
solange ein Sound spielt) und funktioniert komplett offline.

## Funktionen

- **Regeln pro Programm:** ein Sound beim Start, einer beim Schließen, jeweils mit
  Lautstärke und Höchstdauer (mit sanftem Ausblenden; 0 = ganzer Sound).
- **Eigene Sounds** (MP3, WAV, OGG, FLAC, M4A) oder sechs eingebaute: Fanfare, Ta-da!,
  Ding, Level-up, Power-down, Boing.
- **Programm stummschalten**, solange der Sound läuft.
- **Profile**, zum Beispiel „Büro“ und „Feierabend“, umschaltbar im Menü.
- **Ruhemodus:** alle Regel-Sounds aus, mit einem Klick oder Tastenkürzel.
- **Globale Tastenkürzel:** Sound stoppen (Standard Strg+Alt+Umschalt+S, macOS ⌘⌥⇧S)
  und Ruhemodus an/aus (Strg+Alt+Umschalt+R, macOS ⌘⌥⇧R), frei änderbar.
- **Autostart** mit dem System, abschaltbar.
- **Barrierefrei:** vollständig per Tastatur bedienbar, mit Screenreader-Ansagen, sichtbarem
  Fokus, hohem Kontrast, hellem und dunklem Design und ohne Animationen, wenn das System
  „Bewegung reduzieren“ verlangt.

## Bedienung

Nach dem Start sitzt SoundStarter als Notensymbol im Infobereich der Taskleiste (macOS:
Menüleiste). Ein Klick darauf öffnet das Menü:

| Eintrag         | Wirkung                                                       |
| --------------- | ------------------------------------------------------------- |
| Ruhemodus       | Regel-Sounds an/aus; das Symbol wird grau und durchgestrichen |
| Sound stoppen   | Beendet den laufenden Sound sofort (mit kurzem Ausblenden)    |
| Profil ▸        | Wechselt das aktive Profil                                    |
| Einstellungen … | Öffnet das Einstellungsfenster                                |
| Beenden         | Beendet SoundStarter                                          |

Im **Einstellungsfenster** legst du Regeln an: Programm wählen (aus der Liste laufender
Programme oder als Datei), Sound wählen, testen, fertig. Änderungen werden automatisch
gespeichert. Das Fenster belegt nur Speicher, solange es offen ist.

### Kommandozeile

Ein zweiter Aufruf gibt den Befehl an das laufende SoundStarter weiter:

```
soundstarter --stop          # laufenden Sound stoppen
soundstarter --toggle-quiet  # Ruhemodus an/aus
soundstarter --settings      # Einstellungsfenster öffnen
```

Unter **Wayland** gibt es keine globalen Tastenkürzel für Programme. Lege dir dort in den
Systemeinstellungen (GNOME: Tastatur → Eigene Tastenkürzel, KDE: Kurzbefehle) ein Kürzel
an, das einen dieser Befehle ausführt.

## Stummschalten: was jedes System kann

| System  | Wie                                             | Hinweise                                                                                                                                                                                                                                                                                              |
| ------- | ----------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Windows | Lautstärkemixer des Programms (Core Audio)      | Funktioniert für alle Programme mit eigenem Ton. Bei Browsern und Electron-Apps (Teams, Slack) wird auch der Ton ihrer Unterprozesse stummgeschaltet.                                                                                                                                                 |
| macOS   | Audio-Tap (Core Audio)                          | Braucht **macOS 14.2 oder neuer**. Beim ersten Mal fragt macOS nach der Erlaubnis für Audioaufnahme: Sie ist nötig, um den Ton eines Programms abzufangen; SoundStarter nimmt nichts auf. Bei Programmen, deren Ton über Systemdienste läuft (z. B. Safari), kann das Stummschalten wirkungslos sein. |
| Linux   | PulseAudio bzw. PipeWire (mit `pipewire-pulse`) | Funktioniert, sobald einer der beiden Tondienste läuft (Standard bei allen großen Distributionen).                                                                                                                                                                                                    |

Schon vorher stummgeschaltete Programme lässt SoundStarter in Ruhe: Es hebt nur auf, was
es selbst stummgeschaltet hat.

Windows und Linux merken sich die Stummschaltung eines Programms, das stumm beendet wird,
und übernehmen sie beim nächsten Start. Schließt du ein Programm, während sein Sound
läuft, oder stürzt SoundStarter ab, notiert es sich das Programm und schaltet es wieder
laut, sobald es das nächste Mal Ton abgibt.

Unter macOS vor 14.2 startet SoundStarter ganz normal; nur das Häkchen zum Stummschalten
ist ausgegraut, mit einem Hinweis warum.

## Speicherorte

|                       | Windows                                        | macOS                                                 | Linux                                       |
| --------------------- | ---------------------------------------------- | ----------------------------------------------------- | ------------------------------------------- |
| Einstellungen         | `%APPDATA%\dev.soundstarter.app\settings.json` | `~/Library/Application Support/dev.soundstarter.app/` | `~/.config/dev.soundstarter.app/`           |
| Protokoll (max. 1 MB) | `%LOCALAPPDATA%\dev.soundstarter.app\logs\`    | `~/Library/Logs/dev.soundstarter.app/`                | `~/.local/share/dev.soundstarter.app/logs/` |

Ist die Einstellungsdatei beschädigt, legt SoundStarter eine Sicherung daneben
(`settings.broken-<Zeit>.json`), startet mit Standardwerten und sagt Bescheid.

## Entwicklung

### Voraussetzungen

- [Rust](https://rustup.rs) (stable, mindestens 1.95) und Node.js 22+
- Windows: WebView2 (in Windows 11 enthalten)
- macOS: Xcode Command Line Tools
- Linux (Debian/Ubuntu):
  `sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libasound2-dev libpulse-dev libxdo-dev libssl-dev pkg-config`

### Befehle

```
npm ci                      # Abhängigkeiten
npm run tauri dev           # App mit Live-Neuladen starten
npm run tauri build         # Installer bauen (target/release/bundle/)

cargo test --workspace      # Rust-Tests
cargo coverage              # Rust-Tests mit 100-%-Abdeckungspflicht der Logik
cargo clippy --workspace --all-targets -- -D warnings
npm test                    # Tests des Fensters mit 100-%-Abdeckungspflicht
npm run lint && npm run check

node scripts/generate-sounds.mjs               # eingebaute Sounds neu erzeugen
npx tauri icon src-tauri/icons/source/app-icon.svg  # App-Symbole neu erzeugen
```

Linux-Prüfung von Windows aus (Docker):

```
docker build -t soundstarter-linux -f scripts/linux.Dockerfile scripts
docker run --rm -v "$PWD:/work" -v soundstarter-target:/work/target soundstarter-linux cargo test --workspace
```

### Aufbau

```
crates/core        Logik ohne Betriebssystem: Regeln, Ablauf, Ausblenden, Einstellungen
crates/platform    Anbindung je System: Prozesse, Stummschalten, Programmliste, Wiedergabe
src-tauri          App: Infobereich, Fenster, Tastenkürzel, Befehle
src                Einstellungsfenster (Svelte 5, TypeScript)
```

Der Kern ist eine reine Zustandsmaschine (`Engine`): Sie bekommt Ereignisse (Prozessliste,
Zeit, Befehle) und gibt Aufträge zurück (abspielen, ausblenden, stummschalten). Ein eigener
Thread (`Runtime`) führt die Aufträge über schmale Schnittstellen (`ports.rs`) aus. So ist
die gesamte Logik ohne Audiogerät und ohne Betriebssystem testbar.

### Testabdeckung

- **Logik: 100 % Zeilen und Funktionen**, erzwungen von `cargo coverage` und in der CI.
- **Einstellungsfenster: 100 %** Anweisungen, Zweige, Funktionen und Zeilen, erzwungen von
  `npm test`; dazu automatische Barrierefreiheitsprüfung mit axe-core.
- **Systemanbindung** (`crates/platform/src/{win,macos,linux}`, `audio.rs`,
  `src-tauri/src/shell`): Diese Teile reichen nur an Betriebssystem oder Tauri durch. Sie
  werden auf dem jeweiligen System mit echten Prozessen, echtem Ton und echter
  Stummschaltung getestet, aber nicht in die 100-%-Pflicht einbezogen, weil sich Fehler des
  Betriebssystems (z. B. „kein Audiogerät“) nicht zuverlässig herbeiführen lassen.

## Lizenz

MIT, siehe [LICENSE](LICENSE). Die eingebauten Sounds werden von
`scripts/generate-sounds.mjs` synthetisiert und fallen unter dieselbe Lizenz.
