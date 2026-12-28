# Skybox Studio

A desktop environment-texture authoring application built with Rust, Tauri 2, React, TypeScript and Three.js.

## Current status

The repository is at the foundation stage. The first implementation milestone establishes the desktop shell, project serialization, native image inspection and the frontend workspace. Features are added only when their underlying operation is implemented; unfinished tools are not presented as functional.

## Requirements

- Node.js 20+
- npm 10+
- Rust stable toolchain
- Tauri 2 platform prerequisites: https://tauri.app/start/prerequisites/

## Development

```bash
npm install
npm run tauri dev
```

Frontend-only development:

```bash
npm run dev
```

Frontend production build:

```bash
npm run build
```

Rust tests:

```bash
cd src-tauri
cargo test
```

## Architecture

- `src/`: React application and interactive viewport.
- `src-tauri/src/commands.rs`: native commands and project persistence.
- `src-tauri/src/error.rs`: serializable application errors.
- Image decoding and filesystem operations run in blocking worker tasks, not on the UI thread.\n- The first projection core implements bilinear equirectangular-to-six-face cubemap conversion with explicit face orientation and unit tests.

## Project format

A `.skyproj` file is versioned JSON. The current schema stores project identity, name, asset references and active asset. The schema version is validated on load. Atomic replacement is used when writing project files.

## Known limitations

This foundation does not yet claim full HDR/EXR editing, cubemap conversion, seam repair, engine emulation or production export. These will be introduced in subsequent milestones with algorithm tests and explicit format/precision guarantees.
