# panel-lib-gpui (prototype)

panel-lib's overlay rebuilt on [gpui](https://crates.io/crates/gpui) (Apache-2.0), rendered inside Minecraft's GL context.
See [docs/architecture.md](docs/architecture.md) for the design, verification results and the plan.

* Headless renderer/host test: `cd native && cargo run -p panel_host --bin overlay_test -- /tmp`
* Game: `cd fabric && ./gradlew runClient` (1.21.11). Press **J** to toggle the overlay.
* In-game verification (needs MC-Inspector ≥ 0.1.2 with synthetic-input isolation in `fabric/libs`):
  `/usr/bin/python3 scripts/verify_ingame.py`
