<p align="center">
  <img src="assets/logo.svg" alt="SwimMeet logo" width="160" />
</p>

<h1 align="center">SwimMeet</h1>

<p align="center">
  <strong>A fast, modern, cross-platform swim meet manager built in Rust with <code>gpui-kit</code>.</strong><br />
  Native on macOS, Linux, and Windows — fully compatible with DSV8, LENEX, and SDIF meet files.
</p>

---

## Overview

Legacy swim meet software like EasyWK is tied to aging Windows-only architectures and dated interfaces. **SwimMeet** brings meet management into the modern era with a GPU-accelerated UI powered by [`gpui-kit`](https://github.com/zed-industries/zed) and a high-performance Rust core — running natively on the laptops people actually bring on deck today (macOS, Linux, and Windows) without sacrificing compatibility with established federation standards.

## Key Features

* **True Cross-Platform Native App:** Run smoothly on macOS, Linux, or Windows — no VMs, Wine wrappers, or Windows-only lock-in on site.
* **GPU-Accelerated Rust UI (`gpui-kit`):** Responsive, low-latency interface built for speed and clarity during live meets.
* **Full Format Interoperability:** Import, validate, and parse **DSV8**, **LENEX** (`.lef` / `.lxf`), and **SDIF** swim meet exchange formats, with lenient best-effort parsing and structured diagnostics instead of panics on bad input.
* **Reliable Core:** Written in Rust for memory safety, predictable performance, and zero runtime overhead when processing large entry lists and live results.

## Supported Formats

| Format | Import | Export | Notes |
| :--- | :---: | :---: | :--- |
| **DSV8** | ✅ | 🚧 | German Swimming Federation (DSV) line-based standard |
| **LENEX** | 🚧 | 🚧 | European Aquatics / LEN XML standard (`.lef`, `.lxf`) |
| **SDIF** | 🚧 | 🚧 | US Swimming (SDIF / Hy-Tek) record format |

## AI Usage
All parsing in `meet-core` is 100% self-written without use of any coding agents.

## Getting Started

### Prerequisites

* [Rust](https://www.rust-lang.org/tools/install) — the toolchain is pinned via `rust-toolchain.toml`, so `rustup` picks the right one automatically.
* Platform-specific graphics dependencies required by `gpui-kit` (Metal on macOS, Vulkan/X11 on Linux, DirectX on Windows).

### Build & Run

```bash
git clone https://github.com/your-username/swim-meet.git
cd swim-meet

# Launch the GUI app
cargo run -p meet-gui --release

# Or run the CLI demo against the sample meet model
cargo run -p meet-cli

# Run the core test suite
cargo test -p meet-core
```

## Workspace Layout

```
├── assets/logo.svg      # App logo — embedded into the GUI binary, source for the OS app icon
└── crates
    ├── meet-core        # Handwritten parsing/model core: DSV8, LENEX, SDIF codecs + diagnostics
    ├── meet-gui         # gpui-kit desktop app (sidebar, modules, branding)
    └── meet-cli         # Command-line entry point for the core
```

## Branding

The logo lives in [`assets/logo.svg`](assets/logo.svg) and is embedded into the GUI binary at compile time, so in-app rendering never depends on the working directory. To ship your own artwork, replace that one file and rebuild; derive the macOS `.icns`, Windows `.ico`, and Linux desktop-entry icons from it at packaging time.
