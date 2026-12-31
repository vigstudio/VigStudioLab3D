# VigStudio Lab 3D Printer

**English** · [Tiếng Việt](README.vi.md)

A desktop slicer and model workshop for the Bambu Lab A1 with AMS Lite. Open a model, repair it, pose it, paint it, cut it into parts that snap back together, and slice it, all in one window. It runs on Linux and works offline.

![VigStudio Lab with a four-colour bear on the plate](docs/images/overview.png)

> [!WARNING]
> **Experimental.** The A1 G-code, AMS Lite colour changes and printer connection have not been tested on a real printer yet. Read the G-code and watch the first print closely.

The interface is in Vietnamese. This page gives the Vietnamese button names in brackets.

## Features

### Live slicing preview

The Print, Supports and Advanced tabs show the real toolpaths next to the settings. Change a value and the plate is sliced again in the background, with the camera and height unchanged. A model with 240,000 faces updates in about one second. One with a million faces takes 7 to 9 seconds.

Supports come in tree, slim, strong, hybrid, snug and grid styles, with four presets: easy to remove, smooth underside, low waste and sturdy.

![Tree supports next to their settings](docs/images/live-supports.png)

### 3D layer view

Drag the bottom bar and the print grows from the plate up, or comes apart from the top down. **▲ In lên** and **▼ Lùi xuống** play it in either direction. The vertical slider jumps between layers. You can hide each kind of line, see its length, colour by filament, show a single layer, or switch to a flat 2D section.

![The bear cut open at layer 224](docs/images/layers.png)

### Print simulation

Play back the whole print in filament colours, with purge waste, colour changes and filament weight shown beside it.

![Simulated print in filament colours](docs/images/simulation.png)

### Pose without a skeleton (*Chỉnh dáng*)

Drag a hand, head or tail into a new position and the surface bends with it. Click to pin the parts that should stay still, or turn a part with the rotation rings. The foot of the model stays on the plate.

![Raising the bear's arm](docs/images/pose.png)

### Colour (*Tô màu*)

- Colours in OBJ and GLB files are read from textures, materials or vertices and grouped into up to four filament slots.
- Fill a region with one click. The colour stops at sharp creases and at other colours.
- Paint details by hand with a brush.

![Fill tool](docs/images/paint.png)

### Split into parts (*Tách mẫu*)

Cut a model where it naturally narrows, such as the neck, arms or tail, by the anatomy of a standing figure, or along an axis. Each joint can have pegs, magnet pockets or both. The app looks for a printing direction that needs less support, and warns you when a part has no stable base or a joint is too small for a magnet.

![The head separated at the neck, with a locating peg](docs/images/split.png)

### Several plates, sorted by colour (*Xếp theo màu*)

Spread objects over as many 256 × 256 mm plates as you need. One button gives each filament its own plate and gathers multicolour objects together, which saves purge waste.

![Three plates sorted by colour](docs/images/plates.png)

### Mesh repair and shape editing

- **Repair** (*Vá lưới*) closes holes, flips inverted faces and removes extra ones, keeping shape and colour. Badly broken models can be rebuilt as a solid.
- **Add or carve** (*Đắp / Khoét*) boxes, cylinders, spheres, cones and freehand outlines.
- Move, rotate, scale, lay a face on the plate, and undo any of it. The original file is never changed.

### All settings in one place

Search 640+ Bambu Studio settings by Vietnamese name or key. The **Đang dùng** filter lists the 135 that this slicer acts on. The others are only stored in the project.

![Advanced settings](docs/images/settings.png)

### Model library

32 models from NASA, Prusa and RainnWorks, downloaded on demand from their original repositories.

![Model library](docs/images/library.png)

### Printer control over Wi-Fi

Find an A1 on the local network, send a print, watch the camera, set temperatures, and pause or stop. This needs **LAN Only** and **Developer Mode** on the printer. Bambu does not let other software print through its cloud, so for that route the app hands the plate to Bambu Studio. So far this has only been tested against a simulated printer.

![Printer page](docs/images/printer.png)

## File formats

| | Formats |
|---|---|
| Open | STL, 3MF, OBJ, GLB |
| Save | 3MF |
| Export | G-code for the A1 with a 0.4 mm nozzle and PLA |

Draco or Meshopt compressed GLB files and WebP textures are not supported.

## Shortcuts

| Key | Action | Key | Action |
|---|---|---|---|
| V | Select / move | D | Pose |
| R | Rotate | Ctrl + Enter | Slice, then print |
| S | Scale | Ctrl + Z / Y | Undo / redo |
| F | Lay face on plate | ↑ ↓ | Previous / next layer |
| E | Add / carve | ← → | Step through a layer |
| P | Paint | Space | Play / pause the print |

## Build from source

Developed on Linux x86-64 (Ubuntu 24.04 packages) with X11, Rust 1.101 and Node.js 26. There are no prebuilt downloads yet.

**1. System packages**

```bash
sudo apt install build-essential git cmake python3 clang-18 llvm-18 libgtk-3-dev libwebkit2gtk-4.1-dev wmctrl zenity
```

Install Rust with [rustup](https://rustup.rs) and a current [Node.js](https://nodejs.org).

**2. The Blood compiler**

The core algorithms are written in [Blood](https://github.com/jkindrix/blood), a research language. Its repository includes a ready-made compiler.

```bash
mkdir -p ~/.local/opt/vig-blood && cd ~/.local/opt/vig-blood
git clone https://github.com/jkindrix/blood.git source
git -C source checkout 3ceccbd2d0a57d43bf6d45a197fdc90d553eddf2
cat > env <<'EOF'
vigroot="$HOME/.local/opt/vig-blood"
export PATH="/usr/lib/llvm-18/bin:$PATH"
export BLOOD_RUNTIME="$vigroot/source/bootstrap/libblood_runtime_blood.a"
export RUNTIME_A="$BLOOD_RUNTIME" BLOOD_RUST_RUNTIME="$BLOOD_RUNTIME" BLOOD_STDLIB="$vigroot/source/stdlib"
EOF
```

**3. The app**

```bash
git clone https://github.com/vigstudio/VigStudioLab3D.git
cd VigStudioLab3D/desktop
npm ci
npm run build
./build-local.sh --locked
./target/release/vigstudio-lab ../examples/bear.obj
```

## Tests

```bash
cargo test --release                                             # slicing core
cd desktop
for t in printer plates workspace; do node $t.test.js; done      # interface
cargo test --release                                             # app
```

## How it is built

| Folder | Contents |
|---|---|
| `blood/` | Geometry and slicing kernels in Blood |
| `src/` | Slicing core in Rust: calls the kernels, writes 3MF and A1 G-code |
| `desktop/src/` | Tauri backend: import, repair, splitting, posing, printer connection |
| `desktop/*.js`, `desktop/ui/` | Interface in JavaScript and Three.js |
| `examples/` | The sample bear and the script that generates it |
| `docs/` | [Detailed manual in Vietnamese](docs/HUONG-DAN.md) and screenshots |

Polygon offsets use Clipper2 and solid operations use Manifold.

## Known limits

- Only the Bambu Lab A1 with a 0.4 mm nozzle and PLA can be exported.
- Prints with more than 16 million line segments can only be viewed as flat layers.
- Posing does not stop parts from passing through each other, and thin parts that nearly touch may move together.
- Support and stability warnings come from geometry. They do not model adhesion, sagging or strength.

## Credits

- `a1.json` holds the A1 profile and machine G-code from [Bambu Studio](https://github.com/bambulab/BambuStudio), and `desktop/settings.json` is derived from its setting definitions. Bambu Studio is licensed under AGPL-3.0.
- Library models belong to their authors: [NASA](https://github.com/nasa/NASA-3D-Resources), Prusa (GPL v2) and RainnWorks (CC BY-NC-SA 4.0). Each entry in the app links to its source. Thumbnails are in `desktop/ui/models`.

## License

[GNU Affero General Public License v3.0](LICENSE). If you share a modified version, or let people use one over a network, you must offer them its source code under the same license.

The library models and their thumbnails keep their authors' licenses, listed above.

This is an independent project, not affiliated with or endorsed by Bambu Lab.
