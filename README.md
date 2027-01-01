# forager-rs

Experimental Rust reimplementation of Forager. Requires your own copy of the game;
assets are read from its `data.win` at runtime. Do not commit game files.

```sh
cargo run --release -p forager                                          # the main menu
cargo run --release -p forager -- play ../Forager/data.win --slot ../saves/saveData0
cargo run --release -p forager -- play ../Forager/data.win --slot ../saves/saveData0 --host
cargo run --release -p forager -- play ../Forager/data.win --slot ../saves/saveData0 --save-to ../played
cargo run --release -p forager -- play ../Forager/data.win --join <CODE>    # on the other computer
cargo run --release -p forager -- server ../Forager/data.win --slot ../saves/saveData0 --save-to ../served
cargo run --release -p forager -- sprites ../Forager/data.win player    # list sprites
cargo run --release -p forager -- save-check ../saves                   # test saves, writes nothing
```

With no arguments the game looks for `data.win` next to the program, in the current
folder and in Steam's library, and for the original saves where the game keeps them or in
`saves` next to the game folder (`--saves <folder>` otherwise). What you play from the
menu is saved below your system's data folder, in `forager-rs/saves`; the original saves
are only read. Join codes are copied and pasted through the clipboard.

The `play` flags skip the menu. `--host` prints a join code; the guest needs the same `data.win` and receives the host's
world. It works across the internet through iroh's public relays; add `--lan` on both
sides to stay on the local network.

| Action | Keys |
| --- | --- |
| Move | WASD or arrows |
| Use the item in hand (tool, weapon, food, potion, scroll) | Space or left mouse button |
| Pick from the hotbar | 1–0 or mouse wheel |
| Use what is selected (station, building, chest, switch) | E or right click |
| Roll | Shift |
| Put a droid into the selected structure, or take it out | R |

With two players on one machine, the first uses WASD, Space and left Shift, the second the
arrows, Enter, right Shift, and `,` and `.` for the hotbar.

Nothing is saved without `--save-to`. It writes into its own folder, every minute and on
quit, keeps five backups there, and continues from it on the next run. `--slot` is only
read. Guests save nothing.

`server` serves a world to up to four players without a window. It keeps its join code
across restarts (`server.key` in the save folder; anyone with the code can join), saves
every minute, when the last player leaves and when stopped with Ctrl+C or `SIGTERM`.

A server build without window or graphics code:
`cargo build --release -p forager --no-default-features`.

## Development

```sh
sh tools/verify.sh    # format, style, file length and lints
sh tools/fix.sh       # fix what can be fixed automatically
cargo test --workspace
```

The style check is [neonbyte-style](https://git.neonbyte.me/neonbyte1/style):

```sh
cargo install --locked --index sparse+https://git.neonbyte.me/api/packages/neonbyte1/cargo/ neonbyte-style
```

| Crate | Domain |
| --- | --- |
| `assets` | Reading the game's `data.win` |
| `save` | Lossless codec for the original `.cin` save files |
| `sim` | World state and rules on a fixed tick |
| `server` | Owns the world, steps it and admits guests |
| `protocol` | Messages between the server and guests |
| `net` | Peer to peer connections over iroh |
| `client` | Window, input and rendering |
| `forager` | The one binary and its subcommands |

Depends on `libgm` (GPL-3.0-only), so distributed builds must be GPL-3.0.
