# Homestead

A first-person home-upkeep sim that runs in the browser: pressure washing, mowing, lawn and soil care,
gardening, a dog, real local weather, and a story buried in a 2-acre lot. Written in Rust, compiled to
WebAssembly, rendered with WebGPU.

# Work in Progress:
- [ ] Optimize the grass to be more realistic
- [ ] The phone needs to be fixed , apps are a mess themselves
- [ ] Optimize the behaviour of the dog (bathe it, it gets dirty, you can throw a ball, it rests under the tree, chasing butterfly, give it food etc. )
- [ ] Trees need to be updated with new models.
- [ ] Create a proper Loading screen 
- [ ] Fix green House Cabbage patch 
- [ ] Fix soil digging mechanics , yard problems 
- [ ] Fix weather , Solar eclipse like sun
- [ ] When playing for the first time the player should get walkthoughs , and tips to understand how to play

## What you need

| Tool | Version | Why |
|---|---|---|
| Rust (rustup) | stable 1.85+ | builds the game |
| Rust nightly | `nightly-2026-12-01` + `rust-src` | builds the multi-threaded version |
| `wasm32-unknown-unknown` target | — | WebAssembly output |
| `wasm-bindgen-cli` | **exactly 0.2.130** | JavaScript glue (must match the crate version) |
| `naga-cli` | 31.x | checks the shaders at build time |
| Bun | 1.1+ | bundles the TypeScript and runs the dev server |
| Binaryen (`wasm-opt`) | any recent | optional: makes the `.wasm` smaller and faster |
| A WebGPU browser | Chrome, Edge, Brave, Safari 26+, Firefox on Windows/macOS | to play |

## Install

### macOS

```sh
# Xcode command line tools (compiler, linker)
xcode-select --install

# Homebrew packages: Bun and Binaryen (wasm-opt)
brew install oven-sh/bun/bun binaryen

# Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

### Linux

```sh
# a C toolchain and curl (Debian/Ubuntu shown; Fedora: sudo dnf install gcc curl binaryen)
sudo apt install build-essential curl binaryen

# Bun
curl -fsSL https://bun.sh/install | bash

# Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

If your distribution has no `binaryen` package, you can skip it: the build works without `wasm-opt`.

### Both: Rust targets and tools

```sh
rustup target add wasm32-unknown-unknown
rustup toolchain install nightly-2026-12-01 --component rust-src --target wasm32-unknown-unknown

cargo install wasm-bindgen-cli --version 0.2.130 --locked
cargo install naga-cli --version ^31 --locked
```

Check everything is on your `PATH`:

```sh
rustc --version && wasm-bindgen --version && naga --version && bun --version
```

## Build and run

```sh
./build.sh       # validates shaders, builds both wasm versions, bundles into dist/
bun serve.ts     # http://localhost:8080
```

Open <http://localhost:8080> in a WebGPU browser.

`serve.ts` sends the cross-origin isolation headers (COOP/COEP) that the multi-threaded build needs.
Without them, or with `?st` in the URL, the game uses the single-threaded build.

### Linux: enabling WebGPU

Chromium-based browsers on Linux may need WebGPU switched on:

- open `chrome://flags/#enable-unsafe-webgpu` (or `brave://flags/...`) and enable it,
- or start the browser with `--enable-unsafe-webgpu --enable-features=Vulkan`,
- and make sure your GPU's Vulkan driver is installed (Mesa on Intel/AMD: `mesa-vulkan-drivers` or `vulkan-radeon`/`vulkan-intel`).

Firefox on Linux does not support WebGPU yet.

## Tests

```sh
cargo test --release
```

This runs the simulation tests, including a 30-day run against recorded real weather (takes a few minutes).

## Deploy (optional)

The game is a static site in `dist/`. To publish it on Cloudflare (free plan), with your own account:

```sh
bunx wrangler login
bunx wrangler deploy
```

`wrangler.jsonc` and `web/_headers` already set up the isolation headers.

## Controls

Click the game view to capture the mouse, then:

| | |
|---|---|
| Move / look | W A S D + mouse (or arrow keys to turn) |
| Use tool | Left mouse or Space |
| Adjust (nozzle, deck height, tool mode) | Mouse wheel |
| Tools | Hold Tab for the tool wheel, or 1–9, 0 |
| Interact | E |
| Inspect | F |
| Phone | P |
| Camera | K |
| Pause, settings | Esc |

The full list is in the game under Pause → Controls.

Weather data by [Open-Meteo.com](https://open-meteo.com/) (CC BY 4.0).
