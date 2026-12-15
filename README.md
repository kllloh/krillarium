# Krillarium

A sealed pixel-art globe of tiny krill, insects and plants. Nothing goes in and nothing comes out. Keep it in balance, or watch it fall silent.

**[Play in your browser](https://kllloh.github.io/krillarium/)**

![A glass globe, half pond and half mossy bank, with coral krill swimming among waterweed](docs/screenshot.png)

## How it works

Carbon, oxygen, nutrients and water are never created or destroyed. They only move between the air, pond, soil, plants, krill, insects and rot. Blooms and crashes are not scripted; they come out of those flows.

- Algae feed the krill, but too much shades the waterweed.
- Plants make oxygen by day and use it at night.
- Waste rots into nutrients, and rotting uses oxygen.
- Warm water holds less oxygen and makes everything hungrier.
- Beetles eat fallen litter. Fireflies sip from the ferns and glow after dark.

### Seasons

A year lasts 48 days, 12 for each season. The room warms and cools, so a heater setting that was right last month may not be right now.

| Season | What changes |
| --- | --- |
| Spring | Land plants grow faster, flowers open and insect eggs hatch. |
| Summer | Hottest. Warm water holds less oxygen. |
| Autumn | Ferns turn and drop their leaves, which rot into nutrients. |
| Winter | Coldest. Growth slows, snow settles and most insects die, leaving eggs for spring. |

## Controls

| Control | What it does |
| --- | --- |
| Light, Day length | Drive all growth. Very strong light scorches moss. |
| Heater | Corrects for the season. Krill like 16 to 26C. |
| Air pump | Mixes oxygen into the pond. |
| Mist | Moves pond water onto the soil. |
| Minerals | Releases nutrients from stone. |
| Skim algae | Buries a third of the algae on land. |
| Prune | Cuts plants back and frees their nutrients. |
| Hatch | Wakes dormant krill eggs. This is your second chance after a crash. |

Tap the glass to startle whatever is near. Hover over any control for a hint.

| Input | What it does |
| --- | --- |
| Mouse wheel, pinch, `+` `-` | Zoom from 100% to 600% |
| Drag, arrow keys | Look around when zoomed in |
| `0` | See the whole globe |
| `Space`, `1` `2` `3` | Pause and speed |
| `M` | Sound on or off |
| `F` | Full screen |

The ambient sound is synthesised when the game starts, and it follows the tank: chords change with the season, and the pump, mist, crickets, birds and wind come and go. Browsers stay silent until your first click.

The tank saves itself every few seconds and pauses while you are away. The web version keeps it in that browser, and the desktop version in your app data folder (`%APPDATA%\krillarium` on Windows). **New tank** replaces it.

## Run it yourself

You need [Rust](https://rustup.rs).

```
cargo run --release
cargo test
```

To rebuild the web version in `docs/`:

```
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/krillarium.wasm docs/
```

`docs/gl.js` is the browser loader from [miniquad](https://github.com/not-fl3/miniquad), and `docs/audio.js` comes from [quad-snd](https://github.com/not-fl3/quad-snd).

## The look

The picture is drawn in software onto a small canvas, 640x360 or a little larger, and scaled up by whole numbers so pixels stay square: 3x at 1920x1080, 4x at 2560x1440. Wider or taller windows show more room instead of black bars. Only twelve colours are ever used; night, water and reflections swap between them.

| File | Contents |
| --- | --- |
| `src/sim.rs` | The ecosystem, with no drawing |
| `src/scene.rs` | The globe, water, light, weather and creatures |
| `src/audio.rs` | The sound generator |
| `src/canvas.rs` | Palette, pixels and font |
| `src/save.rs`, `docs/save.js` | Where the saved tank is kept |
| `src/ui.rs` | Panel, readings and messages |
| `src/main.rs` | Window, scaling and input |

`krillarium --shot out.png --days 5 --set light=1,pump=0` renders a picture without opening a window.
