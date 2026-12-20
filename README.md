# Angland

Angland is a visual designer for [egui](https://github.com/emilk/egui) user interfaces, written in
Rust and in egui. Drag widgets onto a canvas, try the result, and either load the design in your
program or turn it into Rust code. It runs as a desktop program and in a web browser.

<p align="center">
  <a href="https://github.com/CodeGator/Angland/actions/workflows/check.yml"><img alt="Check status" src="https://img.shields.io/github/actions/workflow/status/CodeGator/Angland/check.yml?branch=main&style=flat-square&label=check&labelColor=16222c&logo=github&logoColor=white"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-fad21e?style=flat-square&labelColor=16222c"></a>
  <br>
  <img alt="Runs on the desktop and in a browser" src="https://img.shields.io/badge/runs%20on-desktop%20%26%20browser-fad21e?style=flat-square&labelColor=16222c">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-fad21e?style=flat-square&labelColor=16222c&logo=rust&logoColor=white">
  <img alt="Unsafe code is forbidden in Angland's own crates" src="https://img.shields.io/badge/unsafe%20code-forbidden-fad21e?style=flat-square&labelColor=16222c">
</p>

![The designer with a form open and its Create button selected](docs/images/designer.png)

**Status:** version 0.4.0 is under construction; 0.3.0 is the latest release. See [HANDOFF.md](HANDOFF.md).

## Features

- **Design by dragging**: widgets from a palette into vertical, horizontal, grid and other
  layouts, with properties, themes and fonts set beside the canvas. Select several widgets at
  once, and copy and paste them between designs. Tables, menus and rich text are there too, and
  parts of a design can be made into components, in the file or imported from other files.
- **Preview** the design as it will run, in light or dark and at phone, tablet or desktop sizes.
- **Load it at run time** with the `angland-runtime` crate, and see edits to the `.frx` file
  appear live.
- **Or generate Rust** (Code view, File → Export Rust, `angland-cli generate`, or a `build.rs`
  step) that needs only egui, version 0.36 exactly. The code keeps its values in a type of your own
  program, raises actions for your buttons, repeats rows for your lists, and can call your own
  function to translate every text (a `.pot` template can be exported, and Preview shows a `.po`
  file). It can also write an `egui_kittest` snapshot test of the screen.
- **Bind to your program**: widgets, conditions, keyboard shortcuts and custom widgets of your own.

## Screenshots

**Try the design as it will run, in light or dark and at several window sizes**

![The Preview tab showing a settings form](docs/images/preview.png)

**Or turn it into Rust code for your program**

![The Code tab showing the generated Rust](docs/images/code.png)

## Getting started

You need Rust (the version pinned in `.github/workflows/check.yml`).

```sh
cargo run -p angland-app            # the designer, in a window
```

Each release on the [Releases page](https://github.com/CodeGator/Angland/releases) has a Windows
installer (`.msi`, which also makes `.frx` files open in Angland), a portable zip and a web version.

`samples/sign-in.frx` is a small design to open. Press F1 in Angland, or choose Help > User guide, for
the user guide. For the browser build, see the
[development notes](docs/development.md).

## Feedback and contributing

The most useful help is to try Angland on your own interfaces and report what goes wrong on the
[Issues page](https://github.com/CodeGator/Angland/issues), with the `.frx` file when you can share
it. Pull requests are welcome too: please read
[how to contribute](CONTRIBUTING.md) first.

## Development

Angland is written in Rust. How the crates fit together, how to add a widget and how to run the
checks are in the [development notes](docs/development.md); what is planned is in the
[roadmap](docs/roadmap.md).

## License

Copyright © 2026 CodeGator. Angland is free software under the
[GNU General Public License, version 3 or later](LICENSE), without any warranty.

Inter and JetBrains Mono (both SIL Open Font License 1.1) are built in; see
`crates/angland-model/fonts/`. Fonts you import are stored inside your design file, so check that
their licences allow that.
