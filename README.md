# forager-rs

Experimental Rust reimplementation of Forager. Requires your own copy of the game;
assets are read from its `data.win` at runtime. Do not commit game files.

```sh
cargo run --release -p forager-game -- ../Forager/data.win                    # two-player sandbox
cargo run --release -p forager-game -- ../Forager/data.win --sprites player   # list sprites
```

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
| `assets` | Reading sprites from `data.win` |
| `game` | The two-player sandbox |

Depends on `libgm` (GPL-3.0-only), so distributed builds must be GPL-3.0.
