# Méga Morpion

**English** · [Français](README.fr.md)

Ultimate tic-tac-toe for macOS and Windows: play on one screen, or between two computers on the same network.

<p align="center">
  <img src="assets/screenshots/en-game-light.png" width="300" alt="Game in progress, light theme">
  <img src="assets/screenshots/en-game-dark.png" width="300" alt="Game in progress, dark theme">
</p>

## Rules

- The board is made of 9 small grids. The cell you play sends your opponent to the matching small grid.
- Win a small grid with 3 in a row. Win the game with 3 small grids in a row.
- If the grid you are sent to is won or full, you may play in any open grid.

## Play

- **Local game**: two players take turns on the same screen.
- **Online, same network**: one player clicks **Create a game** and shares the 6-character code. The other clicks **Join**, types the code, clicks **Search**, checks the address, then **Connect**.

The interface follows your system language (French or English) and theme. The button at the top right switches between light and dark; the app remembers your choice.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/en-home-dark.png">
    <img src="assets/screenshots/en-home-light.png" width="250" alt="Home screen">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/en-wait-dark.png">
    <img src="assets/screenshots/en-wait-light.png" width="250" alt="Waiting with the game code">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/en-join-dark.png">
    <img src="assets/screenshots/en-join-light.png" width="250" alt="Joining with the code">
  </picture>
</p>

Allow the app in the firewall on first launch (private network). Ports: TCP 47321, UDP 47322. After 10 different wrong codes, the game closes itself; just create a new one.

## Think it through

| Action | Effect |
|---|---|
| Right click on a cell | fill it in blue |
| Shift / Ctrl or Cmd / Alt + right click | red / green / yellow |
| Same colour again | clear the cell |
| Right click off the board, or Esc | clear everything |

Colours are only shown on your screen and reset at each new round.

## Download

Installers are built by GitHub Actions (**Windows** and **macOS** workflows, run by hand or on a `v*` tag): `.msi` and `-setup.exe` for Windows, a universal `.dmg` for macOS. Download them from the run's **Artifacts**.

The apps are not signed. On macOS, allow the app once in System Settings → Privacy & Security → **Open Anyway**. On Windows, click **More info** → **Run anyway**.

## Build from source

Requires Rust stable and the Tauri CLI 2 (`cargo install tauri-cli --version "^2"`).

```bash
cargo tauri dev                                  # run the app
cargo test --manifest-path src-tauri/Cargo.toml  # tests
cargo tauri build                                # installer in src-tauri/target/release/bundle
```

Built with Tauri 2, Rust and plain HTML/CSS/JS.
