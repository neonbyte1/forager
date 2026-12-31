# forager-rs

Experimental Rust reimplementation of Forager. Requires your own copy of the game;
assets are read from its `data.win` at runtime. Do not commit game files.

```sh
cargo run --release -p forager -- play ../Forager/data.win              # two-player sandbox
cargo run --release -p forager -- play ../Forager/data.win --slot ../saves/saveData0
cargo run --release -p forager -- sprites ../Forager/data.win player    # list sprites
cargo run --release -p forager -- save-check ../saves                   # test saves, writes nothing
```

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
| `server` | Owns the world and steps it for its players |
| `client` | Window, input and rendering |
| `forager` | The one binary and its subcommands |

Depends on `libgm` (GPL-3.0-only), so distributed builds must be GPL-3.0.
