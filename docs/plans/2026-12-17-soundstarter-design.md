# SoundStarter – Design

Stand: 2026-12-17 · Status: freigegeben

SoundStarter spielt einen eigenen Sound, wenn ein frei gewähltes Programm startet
oder beendet wird. Es läuft unter Windows, macOS und Linux, verbraucht im Leerlauf
so gut wie nichts und ist vollständig barrierefrei bedienbar.

## 1. Anforderungen

| Nr. | Anforderung |
|---|---|
| A1 | Programme frei wählbar (laufendes Programm auswählen oder Programmdatei suchen) |
| A2 | Pro Programm optional ein Sound beim Start und einer beim Schließen |
| A3 | Pro Sound: Datei (MP3, WAV, FLAC, OGG, M4A) oder mitgelieferter Sound, Lautstärke 0–100 %, maximale Dauer (0 = ganz) |
| A4 | Optional: Programm stummschalten, solange sein Start-Sound läuft |
| A5 | Ruhemodus: alle Programm-Sounds aus (Menü + Tastenkürzel) |
| A6 | Profile (z. B. „Büro“, „Feierabend“), umschaltbar im Menü |
| A7 | Tastenkürzel „Sound stoppen“ und „Ruhemodus umschalten“ |
| A8 | Mit dem System starten (abschaltbar) |
| A9 | Windows, macOS, Linux |
| A10 | Leerlauf: ≤ 20 MB Arbeitsspeicher, praktisch 0 % CPU, kein offenes Audiogerät |
| A11 | Barrierefreiheit nach WCAG 2.2 AA |
| A12 | Clean Code, 100 % Testabdeckung der Logik |

## 2. Technik

- **Tauri 2** (Rust-Hintergrundprogramm + Einstellungsfenster als Webview)
- **Rust**: Kernlogik, Prozess-Erkennung, Audio (rodio), Stummschalten (native APIs)
- **Svelte 5 + TypeScript + Vite** für das Einstellungsfenster
- Das Einstellungsfenster existiert nur, solange es offen ist. Beim Schließen
  wird es zerstört; das Programm läuft nur mit Symbol im Infobereich weiter.

### Ordnerstruktur

```
Cargo.toml              Rust-Workspace
crates/core/            Reine Logik, kein Betriebssystem-Code (100 % Abdeckung)
crates/platform/        Betriebssystem-Anbindung (Windows / macOS / Linux)
src-tauri/              Tauri-App: Symbol, Menü, Fenster, Befehle, Verdrahtung
src/                    Einstellungsfenster (Svelte)
scripts/                Generatoren (mitgelieferte Sounds, Icons)
docs/                   Dokumentation
```

## 3. Architektur

„Functional core, imperative shell“:

```
                 ┌──────────── Engine-Thread ─────────────────────────────┐
 Tauri-Befehle ─►│ Runtime ──► Engine (rein, testbar) ──► Effekte          │
 Tray-Menü     ─►│   │  ▲                                    │            │
 Tastenkürzel  ─►│   │  └── Prozess-Snapshots (1×/s)          ▼            │
                 │   └──► Ports: ProcessMonitor, Player, Muter,           │
                 │         SettingsStore, MuteJournal, Notifier, Observer  │
                 └─────────────────────────────────────────────────────────┘
```

- **Engine** (`core::engine`): reiner Zustandsautomat. `handle(input, now) -> Vec<Effect>`.
  Kennt Einstellungen, laufende Programme, aktuelle Wiedergabe, Ruhemodus.
- **Runtime** (`core::runtime`): eine Schleife auf einem eigenen Thread.
  Wartet mit `recv_timeout` auf Nachrichten oder die nächste Frist, holt Snapshots,
  führt Effekte über die Ports aus. Alle Betriebssystem-Objekte (Audio-Stream,
  COM, PulseAudio) leben auf diesem Thread.
- **Ports** (`core::ports`): Traits. Implementierungen in `platform` (echt) und in
  Tests (Fakes).

### Wach-Rhythmus

| Zustand | Aufwachen |
|---|---|
| Leerlauf | 1×/s (Prozess-Snapshot) |
| Sound läuft | alle 250 ms (Ende erkennen, neue Audio-Streams stummschalten) |
| Ausblenden | alle 50 ms |

## 4. Verhalten

- **Start** = erster Prozess eines Programms erscheint. **Schließen** = letzter verschwindet.
- Beim Start von SoundStarter laufende Programme lösen keinen Start-Sound aus,
  ihr Schließen aber schon.
- Mehrere Auslöser im selben Snapshot (z. B. Anmeldung): nur der letzte spielt.
- **Ein neuer Sound ersetzt den laufenden** (der alte wird in 150 ms ausgeblendet).
- **Maximale Dauer**: Ausblendlänge = min(2 s, Dauer/2); danach Stopp.
- **Sound stoppen** (Menü/Tastenkürzel): 150 ms ausblenden.
- **Ruhemodus**: keine Programm-Sounds; Einschalten stoppt einen laufenden
  Programm-Sound. „Testen“ im Fenster funktioniert trotzdem (bewusste Aktion).
- **Lautstärke**: wahrgenommene Lautstärke, Amplitude = (Prozent/100)².
- **Stummschalten**: nur für Start-Sounds mit Häkchen. Ziel = alle Prozesse des
  Programms plus deren Kindprozesse (macOS zusätzlich: gleiche App-Kennung als
  Präfix, z. B. Helper-Prozesse). Während der Sound läuft, wird alle 250 ms
  nachgeschaltet. Danach wird nur wiederhergestellt, was SoundStarter selbst
  stummgeschaltet hat; schon stumme Tonkanäle bleiben unberührt. Vor dem
  Stummschalten kommt das Programm ins Mute-Journal. Es verlässt das Journal erst,
  wenn alles wieder laut ist. Windows und PulseAudio merken sich die Stummschaltung
  eines Tonkanals, der stumm endet, für den nächsten Start des Programms. Endet ein
  Tonkanal also während des Sounds (oder stürzt SoundStarter ab), bleibt das
  Programm im Journal und wird laut geschaltet, sobald es wieder Ton abgibt.
  Nachgeprüft mit einem echten Windows-Kindprozess und einem echten PulseAudio-Server.
- **Programm-Erkennung**: Windows `.exe`-Name, macOS App-Kennung (Bundle-ID,
  Fallback Programmname), Linux Programmname. Immer kleingeschrieben verglichen.

## 5. Fehlerbehandlung

| Fall | Verhalten |
|---|---|
| Sounddatei fehlt / nicht lesbar | Systembenachrichtigung (einmal pro Datei und Sitzung), Log-Eintrag |
| Einstellungsdatei kaputt | Sicherung als `settings.broken-<zeit>.json`, Standardwerte, Benachrichtigung |
| Einstellungsdatei aus neuerer Version | wie kaputt |
| Stummschalten nicht möglich (macOS < 14.2, keine Berechtigung, kein PulseAudio) | Fähigkeit `canMute = false`, Häkchen im Fenster deaktiviert mit Erklärung; Sound spielt trotzdem |
| Kein Audiogerät | Sound entfällt, Log-Eintrag |
| Tastenkürzel ungültig / belegt | Speichern abgelehnt, Fehlermeldung am Feld |
| Globale Tastenkürzel nicht verfügbar (Linux/Wayland) | Hinweis im Fenster auf Kommandozeile (`soundstarter --stop`, `--toggle-quiet`) |

Speichern ist atomar (Zwischendatei + Umbenennen). Log: max. 1 MB, eine Datei.

## 6. Schnittstelle Fenster ↔ Hintergrund

JSON in camelCase.

```ts
type BuiltinSoundId = "fanfare" | "tada" | "ding" | "levelup" | "powerdown" | "boing";
type SoundSource = { kind: "builtin"; id: BuiltinSoundId } | { kind: "file"; path: string };
interface SoundSpec { source: SoundSource; volumePercent: number; maxSeconds: number } // 0–100, 0–600
interface Program { id: string; displayName: string }
interface Rule { id: string; program: Program; onStart: SoundSpec | null; onExit: SoundSpec | null; muteWhilePlaying: boolean }
interface Profile { id: string; name: string; rules: Rule[] }
interface Hotkeys { stopSound: string | null; toggleQuiet: string | null }
interface Settings { schemaVersion: 1; activeProfileId: string; quietMode: boolean; hotkeys: Hotkeys; profiles: Profile[] }
interface Capabilities { platform: "windows" | "macos" | "linux"; canMute: boolean; muteUnavailableReason: string | null; globalHotkeys: boolean }
interface BuiltinSound { id: BuiltinSoundId; name: string }
interface CommandError { code: string; message: string }
```

### Befehle (`invoke`)

| Befehl | Argumente | Ergebnis |
|---|---|---|
| `get_settings` | – | `Settings` |
| `save_settings` | `{ settings }` | – oder `CommandError` (`invalid_settings`, `hotkey_invalid`, `hotkey_unavailable`) |
| `get_capabilities` | – | `Capabilities` |
| `list_builtin_sounds` | – | `BuiltinSound[]` |
| `list_running_programs` | – | `Program[]` |
| `program_from_path` | `{ path }` | `Program` oder `CommandError` (`unknown_program`) |
| `test_sound` | `{ sound }` | – oder `CommandError` (`playback_failed`) |
| `stop_sound` | – | – |
| `get_autostart` | – | `boolean` |
| `set_autostart` | `{ enabled }` | – oder `CommandError` (`autostart_failed`) |

### Ereignisse (`listen`)

| Ereignis | Inhalt | Wann |
|---|---|---|
| `settings-changed` | `Settings` | Jede Änderung: Menü, Tastenkürzel, Kommandozeile und auch Speichern aus dem Fenster (das Fenster muss das Echo seiner eigenen Speicherung verkraften) |
| `playback-changed` | `{ playing: boolean }` | Wiedergabe beginnt/endet |

Validierung (Backend, maßgeblich): mindestens ein Profil, `activeProfileId`
existiert, IDs eindeutig, Profilnamen nicht leer (≤ 40 Zeichen),
Programm-ID nicht leer, ein Programm höchstens einmal pro Profil,
Lautstärke 0–100, maximale Dauer 0–600.

Erster Start: Profile „Büro“ (aktiv) und „Feierabend“, keine Regeln,
Tastenkürzel `CommandOrControl+Alt+Shift+S` (Stopp) und
`CommandOrControl+Alt+Shift+R` (Ruhemodus).

## 7. Symbol im Infobereich

Klick öffnet das Menü (auf allen Systemen gleich, kein versehentliches Umschalten):

```
Ruhemodus            ☐
Sound stoppen
Profil             ▸ ● Büro / ○ Feierabend
────────────
Einstellungen …
Beenden
```

Tooltip nennt Profil und Ruhemodus in Textform. Im Ruhemodus wechselt das Symbol.

Kommandozeile (auch zum Binden eigener Tastenkürzel unter Wayland):
`--stop`, `--toggle-quiet`, `--settings`. Ein zweiter Start leitet an die
laufende Instanz weiter. Autostart startet mit `--autostart` (ohne Fenster).

## 8. Einstellungsfenster

- Kopf: Profilauswahl (aktives Profil), Profilname bearbeitbar, Neu /
  Duplizieren / Löschen, Ruhemodus-Schalter.
- Liste der Regeln als Karten: Programmname, „Beim Start“, „Beim Schließen“
  (je an/aus, Quelle, Lautstärke, max. Dauer, Testen), Häkchen „Programm
  stummschalten, solange der Start-Sound läuft“, Entfernen.
- „Programm hinzufügen“: Dialog mit Suchfeld + Liste laufender Programme
  (Combobox-Muster) und „Programmdatei wählen …“.
- Sounddateien per Dateiauswahl oder Drag & Drop auf die Sound-Zeile.
- Allgemein: Tastenkürzel aufnehmen, Mit dem System starten.
- Änderungen werden automatisch gespeichert (300 ms verzögert); Statusmeldung
  über eine Live-Region.
- Spaß: verspielte, kräftige Gestaltung, Equalizer-Animation beim Testen.

## 9. Barrierefreiheit (WCAG 2.2 AA)

- Semantisches HTML, echte `button`/`label`/`fieldset`, Überschriften-Hierarchie, `lang="de"`.
- Vollständig per Tastatur bedienbar, sichtbarer Fokus, logische Reihenfolge,
  Fokus-Management in Dialogen (natives `<dialog>`).
- Screenreader: sprechende Namen („Sound beim Start von Microsoft Teams“),
  Statusmeldungen über `aria-live`, Fehler mit `aria-describedby` verknüpft.
- Kontrast ≥ 4,5 : 1 (Text) und ≥ 3 : 1 (Bedienelemente), Information nie nur über Farbe.
- Systemeinstellungen respektieren: hell/dunkel, hoher Kontrast (`forced-colors`),
  reduzierte Bewegung, Textvergrößerung bis 200 %.
- Drag & Drop ist nur Zusatz, Dateiauswahl immer per Knopf möglich.
- Das Menü im Infobereich ist ein natives Menü (vom System barrierefrei).
- Sounds dürfen Screenreader nicht dauerhaft übertönen: Stopp-Tastenkürzel,
  Ruhemodus, maximale Dauer.
- Prüfung: axe-core in den Komponententests; manuell NVDA (Windows),
  VoiceOver (macOS), Orca (Linux).

## 10. Qualität und Tests

- Rust: `rustfmt`, `clippy -D warnings` (pedantic), kein `unwrap`/`expect`
  außerhalb von Tests, `unsafe` nur in `platform` mit `SAFETY`-Kommentar.
- TypeScript: `strict`, ESLint (typescript-eslint strict, svelte), Prettier, svelte-check.
- **100 % Abdeckung** (Zeilen) für `crates/core`, die reinen Hilfsfunktionen in
  `crates/platform` und das gesamte Frontend (Zeilen, Zweige, Funktionen),
  erzwungen per Schwellwert.
- Betriebssystem-Anbindungen (FFI) sind dünn gehalten und werden auf dem
  jeweiligen System durch Integrationstests geprüft; die Tauri-Verdrahtung
  (`src-tauri`) durch einen Start-Test. Beide sind aus der Prozentzahl
  ausgenommen und namentlich aufgelistet.
- CI (GitHub Actions) baut und testet auf Windows, macOS und Linux.
