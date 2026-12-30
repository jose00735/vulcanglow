# vulcanglow

Controls the lights of the **ROCCAT Vulcan II Mini** (USB `1e7d:2f09`) on Arch Linux and Windows 11.
No other keyboard is supported.

## Install

- **Arch Linux:** `sudo pacman -U dist/vulcanglow-*.pkg.tar.zst`, then start *vulcanglow* from the menu.
- **Windows 11:** run `vulcanglow-windows-x86_64.exe`. Close ROCCAT Swarm first, or both will fight over the lights.

## Use

Run it without arguments for the window. Commands:

| Command | What it does |
|---|---|
| `vulcanglow set wave 14ff0a` | choose an effect and colour |
| `vulcanglow key W ff0000` | paint one key (static effect) |
| `vulcanglow run` | light the keyboard without a window |
| `vulcanglow show xbox` | play the Xbox start-up show once (11 seconds) |
| `vulcanglow save` | store the static colours in the keyboard itself |
| `vulcanglow info` | firmware version |

Effects: static, breathe, wave, rainbow, ripple, matrix, xbox.

Effects run while the window or `vulcanglow run` is open. To have them from login on Linux:
`systemctl --user enable --now vulcanglow`. The window can be used at the same time.

On Linux the package gives the logged-in user access to the two lighting interfaces only, not to the
ones that carry typing.

## Build

`./build.sh` makes the Linux program, the Windows program and the Arch package in `dist/`.
It runs on Arch Linux, needs `base-devel`, and keeps its compilers in `.toolchain/`.

## Licence and credits

GPL-2.0-or-later. The USB protocol and key map are ported from
[OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB) (Mola19 and contributors).
Not affiliated with ROCCAT, Turtle Beach or Microsoft.
