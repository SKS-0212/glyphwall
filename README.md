---
category: Systems Programming
technologies:
  - Rust
  - macroquad
  - Win32
  - WebAssembly
broke:
  - Saved images came out upside down because the graphics card returns rows from bottom to top
  - The spinning donut had holes until it was drawn with three times as many points
  - A logo on white became a wall of @ signs until the background was removed and shapes were matched
preview: app
---

Glyphwall is a live wallpaper engine for Windows that draws everything with ASCII characters. It runs behind your desktop icons, reacts to the mouse, and can redraw your own pictures as text. A small AI model finds the subject of a photo, on your own computer. The same scenes also run in the browser.

![A neon city at night, drawn with characters](https://raw.githubusercontent.com/SKS-0212/glyphwall/main/docs/city.png)

## Try it

- **In the browser:** https://sks-0212.github.io/glyphwall/
- **On your desktop:** download `glyphwall-windows.zip` from the [latest release](https://github.com/SKS-0212/glyphwall/releases/latest), unzip it and start `glyphwall.exe`. Click the `@` icon next to the clock to change the scene, colors and text size, or to quit.

The program is not signed, so Windows may show a "Windows protected your PC" message the first time.

## Scenes

| Scene | What it shows | What the mouse does |
|---|---|---|
| City | A skyline at night, mirrored in water | |
| Rain | Columns of falling characters | Drops under it fall faster |
| Donut | The classic spinning donut | The donut leans towards it |
| Fire | A burning screen | It is a torch |
| Waves | Slow liquid stripes | Sends out rings |
| Warp | Flying through stars | Steers |
| Picture | Your own PNG or JPEG, with rain falling behind the subject | Makes ripples |
| None | Nothing but the clock | |
| Mirror | You, live from your camera. Only in the browser | Makes ripples |

There are six color themes (neon, matrix, ice, ember, racing, mono), three text sizes and an optional clock. The mouse effects can be switched off.

## Run it from source

    cargo run --release

Useful options:

    cargo run --release -- --window --scene donut
    cargo run --release -- --picture photo.jpg
    cargo run --release -- --picture photo.jpg --cutout off
    cargo run --release -- --scene none --mouse off
    cargo run --release -- --export wallpaper.png --export-size 2560x1440
    cargo run --release -- --help

On Linux and macOS it always opens in a normal window. To build the browser version into `dist\web`, run `scripts\build-web.ps1`. Then `scripts\serve-web.ps1` shows it at http://localhost:8080.

In the browser and in a window, the keys 1 to 8 pick a scene (9 is the mirror in the browser), C the colors, S the text size, T the clock and M the mouse effects. In the browser, X switches the cut-out on and off, R switches the mirror between real colors and the theme, H hides the controls, and a link such as `?scene=rain&palette=matrix&ui=0` opens one scene without them.

## Keep it moving

In the browser, the **Save** menu records 12 seconds as a video file, or saves one frame as a PNG. A saved file cannot follow the mouse or run forever. For a wallpaper that does, use the Windows program.

## How it works

**A scene fills a grid of characters.** Each cell is four bytes: the character and its red, green and blue. Scenes know nothing about windows or pixels, so the same code runs everywhere and is easy to test.

**Pictures are matched by shape.** Every cell is split into twelve zones, and so is every character. The character whose zones look most like the picture wins, so a slanted edge becomes a slash and a bright area becomes something solid.

**The subject comes first.** A logo on a plain background is separated by its color. For a photo, a small neural network (U2-Netp, 4.6 MB) marks the subject. It is then enlarged to fill the screen. A landscape without a clear subject keeps its background. The model runs on your device, and no picture is uploaded. On the web it is loaded with the first photo and runs in a worker, so the animation keeps going.

**The mirror is a picture thirty times a second.** A camera picture is full of noise, and characters would flicker between similar shapes. So every frame is blended with the ones before it, and a character stays until another fits clearly better. The frames never leave the page. The camera starts only after a click or a key, and it stops when you choose another scene or switch to another tab.

**The graphics card draws the text.** Four bytes is exactly one pixel, so the grid is sent to the graphics card as a tiny image. A shader works out which cell each screen pixel belongs to and looks up the shape of that character in a second image. The whole screen is one rectangle.

**The window goes behind the icons.** Explorer draws the desktop in a window called Progman. An undocumented message makes it put the wallpaper in a window of its own, and Glyphwall places itself between that window and the icons. Windows 11 24H2 changed how those windows are arranged, so both layouts are handled.

**It stays out of the way.** It draws 30 frames a second, and only 4 when another window covers the desktop or only the clock is shown. If Explorer restarts, Glyphwall starts again by itself.

## Limits

- It covers the main screen only.
- There is no sound.
- The model is small. It can miss thin details such as hair, or pick the wrong thing in a busy photo. Switch off "Cut out the subject" to see the whole picture.

## Licenses

The code is under the MIT license. The font is JetBrains Mono, under the SIL Open Font License in `assets/fonts/OFL.txt`. The model is [U2-Net](https://github.com/xuebinqin/U-2-Net) (the small version) by Xuebin Qin and others, converted by the [rembg](https://github.com/danielgatis/rembg) project, under the Apache License 2.0 in `assets/model/LICENSE.txt`.
