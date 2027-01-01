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

The main menu starts a saved game or, with `+` in the list of saves, a new one; the red button
beside a save deletes what you played of it here (a save of the original's is only hidden,
its files stay). It also holds the credits and the options. With no arguments the game looks for `data.win` next to the program, in the current
folder and in Steam's library, and for the original saves where the game keeps them or in
`saves` next to the game folder (`--saves <folder>` otherwise). What you play from the
menu, new games included, is saved below your system's data folder, in `forager-rs/saves`;
the original saves are only read. Join codes are copied and pasted through the clipboard.

The `play` flags skip the menu. `--host` prints a join code; the guest needs the same `data.win` and receives the host's
world. It works across the internet through iroh's public relays; add `--lan` on both
sides to stay on the local network.

| Action | Keys |
| --- | --- |
| Move | WASD or arrows |
| Use the item in hand (tool, weapon, food, potion, scroll) | Left mouse button |
| Pick from the hotbar | 1–0, mouse wheel or click |
| Open or use what is selected (station, building, chest, switch, market, vault, slot machine, bank, fish trap, animal, pet, gate, locomotive, people, signpost, bookcase, wardrobe, museum bundle) | E or right click |
| Go on in a dialogue | E or left click |
| Cast the fishing rod and reel in; plant seeds; water, feed, dye, bottle | Left mouse button with the item in hand |
| Markets and vaults: move or trade one, a whole stack | left, right click |
| Lock the vault slot under the mouse (with the skill) | Q |
| Slot machine: stop the next reel | E or left click |
| Drive a locomotive, get off | movement keys, E |
| Player menu: gear, items, build, buy land, exit | Esc; Q and E change tabs |
| Roll | Space |
| Let go of a drawn bow without shooting | right click |
| Put a droid into the selected structure, or take it out | R |
| In a station's menu: amount, half, all, endless | left/right, H, M, I |
| In a station's menu: craft, stop what is being made | Enter, left Ctrl |
| Sort the inventory | left Ctrl in the items tab |

The keys of moving, rolling, interacting, attacking, the menu and "misc" can be changed in the
options. With a keyboard, menus, the skill grid and the placement of buildings are used with
the mouse, as in the original.

### Controllers

| Action | Buttons (Xbox names) |
| --- | --- |
| Move | d-pad or left stick |
| Use the item in hand | X or right trigger |
| Open, use, press what the cursor is on | A |
| Open or close the menu, go back | B |
| Roll | flick the right stick (with a bow or rod it aims instead) |
| Previous and next hotbar place, menu tab | LB, RB |
| Sort, move a whole stack, stop crafting | Y |
| Delete the marked save | X |

A controller that is plugged in is taken, and the options say which device the first player
uses and which pictures the prompts show (Xbox, PlayStation, Switch). With two players on
one machine, the second gets the other controller, or the keyboard or controller the first
does not use. Vibration needs a system that lets it be set; macOS does not.

With two players at one keyboard, the first uses WASD, Space or the mouse for the
item in hand and left Shift to roll; the second the arrows, Enter, right Shift, `,` and `.`
for the hotbar, `/` for the menu and right Ctrl to open or use things and to place.

At night a bed lets you sleep; the night only passes fast while every player is in bed.

Nothing is saved without `--save-to`. It writes into its own folder, every minute and on
quit, keeps five backups there, and continues from it on the next run. `--slot` is only
read. Guests save nothing.

The credits thank the original's supporters by name if `Forager.exe` lies beside `data.win`.

Sounds and music are played from your own game files (`data.win` and `audiogroup1.dat`).

Options start as the original's have them (`config.txt` and `secretSettings.ini` beside its
saves) and are written in the same format to our own `forager-rs/saves`; the original's files
are only read. All twelve languages of the game are there. Vertical sync takes effect at the
next start.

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
| `assets` | Reading the game's `data.win` and audio |
| `save` | Lossless codec for the original `.cin` save files |
| `sim` | World state and rules on a fixed tick |
| `server` | Owns the world, steps it and admits guests |
| `protocol` | Messages between the server and guests |
| `net` | Peer to peer connections over iroh |
| `client` | Window, input, rendering and sound |
| `forager` | The one binary and its subcommands |

Depends on `libgm` (GPL-3.0-only), so distributed builds must be GPL-3.0.
