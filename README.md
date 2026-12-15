# Krillarium

A sealed pixel-art terrarium of tiny krill and plants. Nothing goes in and nothing comes out. Keep it in balance, or watch it fall silent.

**[Play in your browser](https://kllloh.github.io/krillarium/)**

![A glass tank, half pond and half mossy bank, with coral krill swimming among waterweed](docs/screenshot.png)

## How it works

Carbon, oxygen, nutrients and water are never created or destroyed. They only move between the air, pond, soil, plants, krill and rot. Blooms and crashes are not scripted; they come out of those flows.

- Algae feed the krill, but too much shades the waterweed.
- Plants make oxygen by day and use it at night.
- Waste rots into nutrients, and rotting uses oxygen.
- Warm water holds less oxygen and makes everything hungrier.
- Room temperature drifts with a 48-day season, so a setting that was right last month may not be right now.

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

Tap the glass to startle the krill. Hover over any control for a hint. `Space` pauses, `1` `2` `3` set the speed, `F` goes full screen.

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

`docs/gl.js` is the browser loader from [miniquad](https://github.com/not-fl3/miniquad).

## The look

The picture is drawn in software onto a small canvas, 640x360 or a little larger, and scaled up by whole numbers so pixels stay square: 3x at 1920x1080, 4x at 2560x1440. Wider or taller windows show more room instead of black bars. Only twelve colours are ever used; night, water and reflections swap between them.

| File | Contents |
| --- | --- |
| `src/sim.rs` | The ecosystem, with no drawing |
| `src/scene.rs` | The tank, water, light and creatures |
| `src/canvas.rs` | Palette, pixels and font |
| `src/save.rs`, `docs/save.js` | Where the saved tank is kept |
| `src/ui.rs` | Panel, readings and messages |
| `src/main.rs` | Window, scaling and input |

`krillarium --shot out.png --days 5 --set light=1,pump=0` renders a picture without opening a window.
