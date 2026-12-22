# Third-party sources

What is new here is under the [GNU General Public License, version 3](LICENSE). This page lists what comes from
elsewhere, and whose terms still hold for it.

## The Rust crate `gif`

Copyright 2015 nwin and the image-rs developers, under the [MIT](licenses/gif/LICENSE-MIT) or the
[Apache 2.0](licenses/gif/LICENSE-APACHE) license.

| Files | Follow |
|:--|:--|
| `gif/src/lib.rs` | The names of version 0.14.2's `Frame` fields, `DisposalMethod` and `Repeat`, and that a frame's buffer holds one index per sample |
| `gif/src/reader.rs`, `gif/src/writer.rs` | The order of the blocks that the crate reads and writes. The code is new, and the API differs |

`tests/oracle` and `bench/rust` depend on the crate, and `cargo` downloads it. No copy of it is in this repository.

## The GIF89a specification

The formats of the blocks and the four passes of interlacing follow the
[GIF89a specification](https://www.w3.org/Graphics/GIF/spec-gif89a.txt) of CompuServe, 1990, which allows its use in
software. No text of it is copied here, beyond the names of fields.

## weezl-rattle

[weezl-rattle](https://github.com/jiayaoqijia/weezl-rattle/tree/27ef6d3fde43fc1481841620fa43e00e3c0ed7b5) gives the
LZW coding, under GPL-3.0-only. Bazel fetches it at that commit, and no copy of it is in this repository. It is itself a
port of the Rust crate `weezl`, under MIT or Apache 2.0, whose notices it keeps. `tests/oracle` also uses `weezl`
0.1.12, from `cargo`, to check the compressed data on its own.

## Needed to build

[Rattle](https://github.com/anthropics/rattle) and its standard library are under the Apache License 2.0. They aren't
part of this repository, but a program that you build contains parts of them.
