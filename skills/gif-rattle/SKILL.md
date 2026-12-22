---
name: gif-rattle
description: "Use gif-rattle, a GIF reader and writer for Rattle. Use when Rattle code (.rt or .rs files) reads or writes GIF images or animations as indexed frames, when porting Rust code that uses the `gif` crate, or when a proof needs GIF interlacing, rectangle, palette or control-block arithmetic."
license: GPL-3.0-only
---

# gif-rattle

Reads and writes GIF89a streams as indexed frames, one rectangle of palette indices per frame, in display order. The
arithmetic of the format is proved in four small libraries. The stream code is Rust in Rattle's dialect: proved free of
undefined behaviour, and tested against the crate `gif` 0.14.2, but without a contract that says what it reads or writes.

## Set up

Rattle builds on x86-64 Linux only. On another system, work in a Linux machine that has a built checkout of
[Rattle](https://github.com/anthropics/rattle). This library is proved with Rattle's commit `3237c1496`.

1. Look for a checkout of `gif-rattle`. If there is none, clone `https://github.com/jiayaoqijia/gif-rattle.git` beside
   the project.
2. Add this to the project's `MODULE.bazel`, with the real paths. Every module has to use the same `rattle`. Bazel
   fetches `weezl-rattle`, for LZW, by itself.

   ```starlark
   bazel_dep(name = "rattle")
   local_path_override(module_name = "rattle", path = "../rattle/rattle")

   bazel_dep(name = "gif_rattle")
   local_path_override(module_name = "gif_rattle", path = "../gif-rattle")
   ```

3. Add `"@gif_rattle//gif"` to the `deps` of the target in `BUILD.bazel`, beside `"@rattle//library/std"`. Add
   `"@gif_rattle//gif_rows"` and the others too if your code calls them.

## Call it

[`example/src/main.rs`](../../example/src/main.rs) is a whole program that every build compiles. It writes two frames
and reads them back:

```rust
use gif::{Decoder, Encoder, Frame, Repeat};

let mut writer = Encoder::new(Vec::new(), 4, 5, &[0, 0, 0, 250, 240, 230])?;  // screen and global RGB table
writer.set_repeat(Repeat::Infinite)?;                                            // before the first frame
writer.write_frame(&Frame { width: 4, height: 5, interlaced: true, buffer: vec![0; 20], ..Frame::default() })?;
let bytes = writer.finish()?;                                                    // writes the trailer

let mut reader = Decoder::new(bytes.as_slice())?;
while let Some(frame) = reader.read_next_frame()? {
    let colors = frame.palette.as_deref().or(reader.global_palette());          // a local table wins
}
```

- **Buffers are always in display order**, also for `interlaced: true`. That differs from the crate `gif`, whose writer
  takes interlaced rows in the order of the wire.
- **There is no conversion to RGBA**, no compositing of frames and no quantization. A frame is the rectangle that the
  stream holds, at `left`, `top`. Applying `dispose` and `transparent` is up to the caller.
- **`Limits`** caps bytes, samples and frames over the whole stream. `Decoder::with_limits` and `Encoder::with_limits`
  take it. Defaults are 32 MiB, 16,777,216 samples and 1,024 frames.
- **After an error, a `Decoder` or `Encoder` only gives `Error::Failed`.** Throw away what the writer wrote.
- `repeat()` is known after the first `read_next_frame`.
- The reader is stricter than most: it refuses a transparent index or a sample outside the active table, trailing
  compressed data, a missing LZW end code, reserved disposal methods and a second control block for one image.

## Prove with it

`gif`'s own functions have no contracts, so a proof can't build on what they return. The proved libraries can be
called directly:

| Function | Contract, in terms of the library's `specs` |
|:--|:--|
| `gif_rows::rank(h, y)`, `display(h, i)` | `Some (rank h y)` if `y < h`, else `None`; and the two are inverse |
| `gif_rows::reorder(samples, w, h, to_wire)` | `Some (reorder samples w h to_wire h)` if the length is `w * h`, else `None` |
| `gif_rect::area(cols, rows, x, y, w, h)` | `Some (w * h)` for a nonempty rectangle inside the screen, else `None` |
| `gif_rect::reserve(left, frames, pixels)` | The budgets after one more frame, or `None` |
| `gif_palette::entries(flags)`, `check(samples, n)` | The size of a color table, and whether every sample is below `n` |
| `gif_control::control`, `parse`, `word`, `split` | The packed control byte and little-endian words, each with its inverse |

## Check your work

- `bazel run //PACKAGE:NAME.dev` lists open goals in seconds to minutes, but gives no verdict. Only `bazel build` with
  exit status 0 does.
- The first build also checks Rattle's standard library, which takes about half an hour on 8 cores.
- If a goal stays open, strengthen an invariant or add a lemma. Don't weaken a contract, and don't use `unproved`,
  `proved = False` or an axiom, because then the proof says nothing.
- Rattle's own `rattle` and `antt` skills explain contracts, invariants and tactics.

## License

The library is under GPL-3.0. Tell the user if their project isn't under a compatible license, because a program that
contains the library can then not be distributed.
