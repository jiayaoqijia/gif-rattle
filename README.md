# gif-rattle

Read and write indexed GIF frames on blocking streams. This private research
checkpoint implements part of [gif 0.14.2](https://crates.io/crates/gif/0.14.2)
with its own API. It handles interlaced rectangles, RGB tables, control metadata
and Netscape loop counts. No rendering, compositing, quantization, async I/O,
plain text extension, external color tables or arbitrary metadata preservation.

**Unaudited. Use synthetic inputs only.** The Rust parser, writer and LZW
orchestration have tests. The proofs cover individual operations.

## Using the codec

- Use `//gif` and the [example](example/src/main.rs). Both directions use
  indexed rectangles in display order. On an interlaced frame, the writer
  orders rows for transmission and the reader restores display order while
  retaining the flag. Delays count hundredths of a second.
- Call `Decoder::with_limits` and then `read_next_frame` until it returns
  `Ok(None)`. Inspect `repeat()` after the first frame. The local table takes
  precedence over `global_palette()`. A trailer ends this stream. Recover
  the source with `into_inner()` to process a suffix. A failure ends decoding.
- Create an `Encoder::with_limits` with RGB triples, or an empty global table
  if every frame has its own palette. Set repeat before writing frames.
  Call `write_frame` for each rectangle and `finish` explicitly. The writer
  pads tables to powers of two. Pixel indices and transparency must refer to
  supplied colors. The reader sees all entries including padding. Discard
  output on any sink error.
- `Limits` applies across frames. Defaults allow 32 MiB of wire bytes,
  16,777,216 indexed samples and 1,024 frames. Interlace conversion needs
  a second raster. The writer stages compressed data per frame. Budget
  memory and time independently. Allocation failure can abort the process.
- The reader accepts GIF87a and GIF89a signatures and requires at least one
  complete nonempty image. It skips comments and unrelated application data.
  It checks image bounds, palette indices, exact raster length and the LZW end
  code. It rejects trailing compressed bytes, reserved disposal methods and
  duplicate control blocks. The writer emits GIF89a, sets the background
  index to zero and omits pixel aspect information. Neither direction claims
  full format validation or identical rejection behavior to the reference.

## Quick start

Use x86-64 Linux, Bazel 9.4.0, Git, Cargo and the
[Rattle compiler](https://github.com/anthropics/rattle/tree/3237c1496)
at `../rattle/rattle`. Bazel fetches the pinned
[weezl-rattle](https://github.com/jiayaoqijia/weezl-rattle/tree/27ef6d3fde43fc1481841620fa43e00e3c0ed7b5)
for raw GIF LZW. Cargo fetches the comparison dependencies.

```bash
bazel build //...
bazel-bin/example/example
mkdir -p build
cargo run --locked --manifest-path tests/oracle/Cargo.toml >build/fixtures
bazel-bin/tests/vector_test/vector_test build/fixtures build/written
cargo run --locked --manifest-path tests/oracle/Cargo.toml -- check <build/written
```

## Formal verification

The models cover selected rules of the
[GIF89a specification](https://www.w3.org/Graphics/GIF/spec-gif89a.txt).

| Total Rattle library | Contract |
|---|---|
| [gif_rows](gif_rows/specs) | Four-pass row numbering from Appendix E, both inverse identities and bounds for accepted rows |
| [gif_rect](gif_rect/specs) | Nonempty rectangle containment, area and exact remaining pixel and frame allowances |
| [gif_palette](gif_palette/specs) | Color-table size from descriptor flags and whether every byte is below the supplied color count |
| [gif_control](gif_control/specs) | Disposal, user input and transparency flags and reversible little-endian words |

Rust selects the active palette, parses blocks, converts row buffers, handles
I/O errors and enforces byte limits. There is no proof of the complete
container, streaming equivalence or a file round trip. The reference writer
takes pre-interlaced rows. The oracle independently enumerates the four
passes and checks the other direction through the upstream decoder.

## Linux comparisons

The locked oracle generates 128 streams with 512 frames and eight global
palette sizes. Tests read each stream under four input chunk sizes, compare
each display-order raster and its metadata, then write through a one-byte
sink. The upstream reader decoded all 512 emitted frames with frame bounds
checking enabled. A separate raw weezl 0.1.12 check consumed the complete
compressed payload of every frame from both writers, including the LZW
end marker, and matched the expected transmission-order samples.

**Compatibility limit.** The optional `gif` 0.14.2 streaming setting
`check_lzw_end_code(true)` returned `EndCodeNotFound` on the same 18 of
128 streams from each writer. The other 110 passed in that mode.
The comparison checks agreement per stream. It makes no general claim
about acceptance by other decoders or identical compressed bytes.

Eight [value substitutions](evidence/controls.tsv) left open return goals.
A ninth affected only a loop invariant and is excluded from this count.

GPL-3.0-only. The Rust comparison uses gif 0.14.2 under MIT or Apache-2.0.
The pinned weezl-rattle dependency is GPL-3.0-only.
