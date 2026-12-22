<p align="center">
  <img src="docs/img/icon-256.png" width="96" alt="Rachas TF2">
</p>

<h1 align="center">Rachas TF2</h1>

<p align="center">
  <b>Your killstreak, always in sight.</b><br>
  A tiny, VAC-safe killstreak counter overlay for Team Fortress 2, written in Rust.
</p>

<p align="center">
  <a href="https://github.com/ElTal74/rachas-tf2/releases/latest/download/RachasTF2.exe"><b>Download</b></a> ·
  <a href="https://eltal74.github.io/rachas-tf2/">Website</a> ·
  <a href="#español">Español</a>
</p>

<p align="center">
  <img src="docs/img/en/settings-general.webp" width="820" alt="Settings window">
</p>

## What it does

Rachas TF2 shows your **best** and **current** killstreak in the bottom-left corner of the screen, in the TF2 HUD font, while you play. You don't need a killstreak weapon and your HUD stays the same.

- **CURRENT** resets when you die or switch teams. **BEST** stays until the match ends.
- **Trembles** when you are about to beat your best streak, harder the closer you get.
- **Sounds** for kills, new records, milestones, deaths and team changes. It uses the TF2 sounds straight from your game files, or any `.wav` / `.mp3`.
- **Fair end of round**: when a round or match ends, the losing team is defenseless. Kills during that humiliation don't count, and dying defenseless doesn't break your streak. TF2 doesn't log round ends, so the app spots them in the kill feed (a burst of crit kills by one team). Backstabs and headshots never trigger it.
- **Warm-up and setup don't count**: neither kills nor deaths count while waiting for players or during setup time. TF2 doesn't log these phases, so they are estimated from the map change, the players present when you join and the time; counting resumes as soon as someone captures or defends a point. Adjustable in Behavior.
- **A record for every class**: the class is detected from the weapon you kill with. Each of the 9 classes keeps its own all-time record (with date and map) next to your global record, and the counter can show the one for the class you are playing.
- **Animations**: rolling numbers (up, down or fade), pop, bounce or jump on each kill, sparks and a rainbow on record streaks, a pulsing glow and a shake when you die, with adjustable strength.
- **Text and colors**: label size, italics, alignment, one color per line, a number that heats up as your streak grows, a permanent glow and a rounded background panel.
- **130+ options** on nine settings pages, each with a live preview: lines, labels, font, colors, gradient, outline, shadow, position, visibility, hotkeys…
- **12 themes**: Liquid Glass, Pure Black, Dark, TF2 Classic, Dracula, Nord, Catppuccin, Tokyo Night, Gruvbox, RED Team, BLU Team and Light.
- **13 languages**: English, Español, Português (Brasil), Deutsch, Français, Italiano, Polski, Русский, Українська, Türkçe, 简体中文, 日本語, 한국어.
- **Tray menu** with your stats, **global hotkeys**, **all-time stats** (best streak with date and map), start with Windows, close with TF2.
- **Tiny**: a single ~1.6 MB exe, about 20 MB of RAM, no installer, no runtimes.

## Is it safe?

Yes. It doesn't inject anything, doesn't read the game's memory and doesn't modify game files. It only reads `console.log`, a text file TF2 writes itself when launched with `-condebug`, and draws a transparent window on top of the game.

## Install

1. Download [`RachasTF2.exe`](https://github.com/ElTal74/rachas-tf2/releases/latest/download/RachasTF2.exe) and put it in any folder. It keeps `config.ini` and `stats.ini` next to the exe.
2. In Steam, open **Team Fortress 2 → Properties → Launch options** and add `-condebug`.
3. Run the app (it lives in the tray) and launch TF2 in **windowed** or **borderless** mode. Right-click the tray icon for the menu, double-click it for settings.

The exe isn't code-signed, so SmartScreen may warn you the first time: **More info → Run anyway**.

## Build

Requires Rust with the MSVC toolchain (Windows 10/11, 64-bit).

```
git clone https://github.com/ElTal74/rachas-tf2
cd rachas-tf2
cargo build --release
```

The exe ends up in `target/release/RachasTF2.exe`. The only crates are [tiny-skia](https://crates.io/crates/tiny-skia) and [ttf-parser](https://crates.io/crates/ttf-parser); everything else is plain Win32. Translations live in [`lang/`](lang).

---

## Español

**Tu racha de kills, siempre a la vista.** Rachas TF2 muestra tu racha **máxima** y la **actual** abajo a la izquierda, con la fuente del HUD de TF2, mientras juegas. No necesitas un arma con contador y tu HUD no cambia.

- **ACTUAL** se reinicia al morir o al cambiar de equipo; **MÁXIMO** se mantiene hasta que acaba la partida.
- **Tiembla** cuando estás a punto de superar tu mejor racha.
- **Fin de ronda justo**: cuando acaba la ronda o la partida, el equipo que pierde está indefenso. Las kills de esa humillación no cuentan y morir indefenso no rompe tu racha. Se detecta solo en el registro de muertes (una ráfaga de kills con crítico de un equipo); las puñaladas y los headshots nunca la activan.
- **El calentamiento y la preparación no cuentan**: ni kills ni muertes. TF2 no escribe estas fases en el log, así que se estiman con el cambio de mapa, los jugadores que hay al entrar y el tiempo; se vuelve a contar en cuanto alguien captura o defiende un punto. Se ajusta en Comportamiento.
- **Un récord para cada clase**: la clase se detecta por el arma con la que matas. Cada una de las 9 clases guarda su récord de siempre (con fecha y mapa) además de tu récord global, y el contador puede mostrar el de la clase que llevas.
- **Más estilo**: tamaño de las etiquetas, cursiva, alineación, un color por línea, un número que se calienta con la racha, brillo permanente, panel de fondo, chispas, arcoíris y animaciones de kill (pop, rebote o salto).
- **Sonidos** al matar, batir el récord, llegar a un hito, morir o cambiar de equipo (los de TF2 o cualquier `.wav` / `.mp3`).
- **Animaciones** fluidas, **más de 130 opciones**, **12 temas**, **13 idiomas**, menú de bandeja, atajos globales y estadísticas de siempre.
- Un único exe de ~1,6 MB que usa unos 20 MB de RAM.

**¿Es seguro?** Sí. No inyecta nada ni lee la memoria del juego: solo lee `console.log`, que TF2 escribe cuando lo abres con `-condebug`.

**Instalación**

1. Descarga [`RachasTF2.exe`](https://github.com/ElTal74/rachas-tf2/releases/latest/download/RachasTF2.exe) y ponlo en cualquier carpeta.
2. En Steam: **Team Fortress 2 → Propiedades → Opciones de lanzamiento** y añade `-condebug`.
3. Abre la app (vive en la bandeja) y juega a TF2 en modo **ventana** o **sin bordes**.

---

<sub>Made by ElTal · MIT License · Team Fortress 2 is a trademark of Valve Corporation. This project is not affiliated with or endorsed by Valve.</sub>
