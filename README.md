# Color Picker

A simple Windows color picker built with Rust and GPUI. Pick colors from your screen, adjust RGB values, and copy colors in HEX, RGB, HSL, or HSV format.

## Screenshots

![Color Picker showing a blue color with RGB sliders and color values](screenshots/Screenshot_6.png)

![Color Picker in picking mode showing a sampled color](screenshots/Screenshot_1.png)

## Features

- Pick colors from anywhere on your screen outside the app.
- Hold the left mouse button and drag to sample colors continuously.
- Adjust red, green, and blue values with sliders.
- Preview colors and view HEX, RGB, HSL, and HSV values.
- Copy color values to the clipboard.
- Pin the window above other apps.

## Usage

1. Click **Pick** to enter picking mode.
2. Click outside the app to sample a color. Hold the left button and drag to keep sampling while the mouse moves.
3. Click **Picking....** to stop picking.
4. Use the sliders to adjust the color, or click a copy icon to copy a value.
5. Use the pin button in the title bar to toggle always-on-top mode.

## Pick mode and drag sampling

This fork adds:

- `--pick` or `-p` starts directly in picking mode.
- Hold the left mouse button and drag to keep sampling as the pointer moves. The preview, sliders, and values update live. The position on release sets the final color.
- The click that starts a pick is swallowed, but mouse movement is not blocked. Points over the Color Picker window are ignored.

```powershell
.\target\release\color_picker.exe --pick
```

## Build and run

Requires Windows, Rust with Cargo, and Visual Studio Build Tools with the C++ build tools and Windows SDK.

Run a development build:

```powershell
cargo run
```

Build an optimized release:

```powershell
cargo build --release
```

The executable is saved to `target\release\color_picker.exe`.
