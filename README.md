<p align="center">
  <img src="docs/logo.svg" width="112" alt="" />
</p>

<h1 align="center">gif-rattle</h1>

<p align="center">
  <strong>Indexed GIF frames, with the format's arithmetic proved</strong>
  <br />
  Part of the Rust crate <a href="https://github.com/image-rs/image-gif"><code>gif</code></a>, rewritten in <a href="https://github.com/anthropics/rattle">Rattle</a>
</p>

<p align="center">
  <a href="#formal-verification"><img src="https://img.shields.io/badge/proofs-machine--checked-brightgreen" alt="proofs: machine-checked" /></a>
  <img src="https://img.shields.io/badge/unsafe-none-brightgreen" alt="unsafe: none" />
  <img src="https://img.shields.io/badge/axioms-none-brightgreen" alt="axioms: none" />
  <a href="#tests"><img src="https://img.shields.io/badge/tested%20against%20gif%200.14.2-512%20frames%20both%20ways-blue" alt="tested against gif 0.14.2: 512 frames both ways" /></a>
  <a href="#security"><img src="https://img.shields.io/badge/status-research%2C%20unaudited-orange" alt="status: research, unaudited" /></a>
</p>

<p align="center">
  <a href="https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56"><img src="https://img.shields.io/badge/Rattle-3237c1496-blue?logo=anthropic&amp;logoColor=white" alt="Rattle: 3237c1496" /></a>
  <a href="https://github.com/image-rs/image-gif"><img src="https://img.shields.io/badge/port%20of-gif-dea584?logo=rust&amp;logoColor=white" alt="port of: gif" /></a>
  <img src="https://img.shields.io/badge/platform-x86--64%20Linux-555555?logo=linux&amp;logoColor=white" alt="platform: x86-64 Linux" />
  <a href="#use-it-with-an-ai-model"><img src="https://img.shields.io/badge/AI%20skill-included-d97757?logo=claude&amp;logoColor=white" alt="AI skill: included" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-a42e2b?logo=gnu&amp;logoColor=white" alt="license: GPL-3.0" /></a>
</p>

<p align="center">
  <a href="#quickstart">Quickstart</a> &middot;
  <a href="#formal-verification">Formal verification</a> &middot;
  <a href="#what-it-took">What it took</a> &middot;
  <a href="#design">Design</a> &middot;
  <a href="#api">API</a> &middot;
  <a href="#tests">Tests</a> &middot;
  <a href="#benchmarks">Benchmarks</a> &middot;
  <a href="#use-it-with-an-ai-model">AI skill</a> &middot;
  <a href="#faq">FAQ</a>
</p>

---

> [!WARNING]
> **This is a research project, and it isn't ready for production.** Rattle is itself a research preview, and
> nobody has audited this code for security. The interface may change without notice. Use it on inputs that you trust.

> [!IMPORTANT]
> **Tested, but not proved:** the stream code in `gif` itself: which blocks the reader accepts, how it joins sub-blocks
> and drives LZW, how it charges `Limits`, and what the writer emits. It is Rust in Rattle's dialect, so it is proved
> free of undefined behaviour, and every test stream is compared with the crate `gif` 0.14.2 in both directions.
> **Proved:** the arithmetic that it calls, in four libraries (interlace order and the reordering of rows, rectangles and
> budgets, color tables, the control block), and the steps of LZW in
> [weezl-rattle](https://github.com/jiayaoqijia/weezl-rattle/tree/27ef6d3fde43fc1481841620fa43e00e3c0ed7b5), whose
> own stream code is tested in the same way.
> **Missing:** RGBA output, compositing, quantization, the plain text extension and async I/O. The
> [whole list](#what-is-missing) is below, with the ways in which the reader is [stricter](#how-it-differs).

GIF is the format of small animations and of many old images on the web. A GIF stream holds one or more frames. Each is
a rectangle of indices into a color table of up to 256 colors, compressed with LZW, and its rows may be sent in four
interlaced passes. This library reads and writes such frames as indices, in display order, which is the first step of
what most programs use the crate `gif` for. A rectangle bound that is off by one, a table of the wrong size or a row in
the wrong pass gives an image that is slightly wrong, or in C a read out of bounds. Here those computations have
contracts that are proved, and the code that uses them is proved never to read or write out of bounds.

```rust
use gif::{Decoder, Encoder, Frame, Repeat};

fn main() -> gif::Result<()> {
    let palette = [0, 0, 0, 250, 240, 230];
    let mut writer = Encoder::new(Vec::new(), 4, 5, &palette)?;
    writer.set_repeat(Repeat::Infinite)?;
    let first = Frame {
        width: 4,
        height: 5,
        delay: 5,
        interlaced: true,
        buffer: (0..20).map(|i| u8::from(i % 5 == 0)).collect(),
        ..Frame::default()
    };
    writer.write_frame(&first)?;
    let bytes = writer.finish()?;
    let mut reader = Decoder::new(bytes.as_slice())?;
    assert_eq!(reader.read_next_frame()?, Some(first));
    assert_eq!(reader.repeat(), Repeat::Infinite);
    assert!(reader.read_next_frame()?.is_none());
    Ok(())
}
```

That is a shorter form of [`example/src/main.rs`](example/src/main.rs), which every build compiles and the quickstart
runs.

| Claim | Status |
|:--|:--|
| Each row of an interlaced frame goes where appendix E of GIF89a says, in both directions | **Proved** (`gif_rows`) |
| A frame's rectangle is nonempty and inside the screen, and the budgets shrink by exactly its size and one frame | **Proved** (`gif_rect`) |
| A color table has the size that its flags give, and the check of samples against the number of colors is exact | **Proved** (`gif_palette`) |
| The control byte and the little-endian words are read and written exactly, each with its inverse | **Proved** (`gif_control`) |
| LZW: the dictionary, one step of the encoder and of the decoder, and the packing of codes into bits | **Proved** in [weezl-rattle](https://github.com/jiayaoqijia/weezl-rattle/tree/27ef6d3fde43fc1481841620fa43e00e3c0ed7b5), whose loop over a stream is tested |
| No program built here has undefined behaviour, whatever bytes it reads | **Proved** |
| The reader gives the frames that `gif` 0.14.2 wrote, and `gif` reads back what this writer writes | **Tested**: 128 streams, 512 frames, both ways |
| The writer emits the bytes that `gif` 0.14.2 emits | **Tested** only for the benchmark's stream, where they are identical. No general claim |
| Speed | **Measured**: 2.6 times slower to read and 6 times slower to write than Rust, see [Benchmarks](#benchmarks) |
| Every stream that another decoder accepts is accepted here | **No claim**: the reader is [stricter](#how-it-differs) |

## Features

- **Read** GIF87a and GIF89a: the screen and the global table, then one frame at a time with `read_next_frame`, each
  with its rectangle, local table, delay, disposal method, user-input flag, transparent index and interlace flag, and
  the Netscape loop count.
- **Write** GIF89a frame by frame, with global and local tables, every control field, interlacing and a loop count.
- **Display order in both directions.** Interlaced buffers are reordered by the proved `gif_rows::reorder`.
- **Limits** on bytes, samples and frames over the whole stream, charged before memory is taken for a frame.
- **Blocking I/O** on any `Read` or `Write`. The reader never reads past the trailer, and `into_inner` gives the source
  back.
- No `unsafe`, no axioms.

## Quickstart

You need x86-64 Linux with AVX2, gcc, Python 3, Git, Rust with Cargo, and
[Bazelisk](https://bazel.build/install/bazelisk), installed as `bazel`. Rattle has no package manager and no binary
release, so build its compiler from source first. That takes four to six hours, needs [rustup](https://rustup.rs) and
32 GiB of memory, and has to be done once. Rattle's
[README](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#building-from-source)
says more.

```
# Rattle, at the commit that this repository is proved with
git clone https://github.com/anthropics/rattle.git
git -C rattle checkout 3237c1496
(cd rattle/antt && rustup target add x86_64-unknown-linux-musl)
(cd rattle/rattle && ./bootstrap.sh)
```

Then get this repository beside it, check every proof, and run the tests. Bazel fetches weezl-rattle at a fixed commit,
and Cargo fetches the crates of the comparison, at the versions of its lock file:

```bash
git clone https://github.com/jiayaoqijia/gif-rattle.git
cd gif-rattle
bazel build //...
bazel-bin/example/example

# Write the test streams with the Rust crate, read and write them again here, and read those with the Rust crate
mkdir -p build
cargo run --locked --manifest-path tests/oracle/Cargo.toml >build/fixtures
bazel-bin/tests/vector_test/vector_test build/fixtures build/written
cargo run --locked --manifest-path tests/oracle/Cargo.toml -- check <build/written
```

The first build also checks the proofs of Rattle's standard library, which took about a quarter of an hour on 32 cores.
This repository's own proofs take about a minute more.

### In your own project

Add this to your `MODULE.bazel`, with the real paths:

```starlark
bazel_dep(name = "rattle")
local_path_override(module_name = "rattle", path = "../rattle/rattle")

bazel_dep(name = "gif_rattle")
local_path_override(module_name = "gif_rattle", path = "../gif-rattle")
```

Then put `"@gif_rattle//gif"` in a target's `deps`, beside `"@rattle//library/std"`, and the proved libraries, such as
`"@gif_rattle//gif_rows"`, if your code calls them.

## Formal verification

`bazel build` checks the proof of every contract, and makes no executable if one fails. The four proved libraries rest
on definitions in their `specs` folders, which are plain arithmetic on natural numbers and lists. This is the core of
interlacing, from [`gif_rows/specs/Lib.antt`](gif_rows/specs/Lib.antt):

```
-- GIF89a E. A pass begins after the rows divisible by its predecessor's step.
rank h y =                                   -- the place on the wire of display row y
    cond (eqb (y % 2) 1) ((h + 1) / 2 + y / 2)
       (cond (eqb (y % 4) 2) ((h + 3) / 4 + y / 4)
          (cond (eqb (y % 8) 4) ((h + 7) / 8 + y / 8) (y / 8)))

source h to_wire n = cond to_wire (display h n) (rank h n)

reorder _ _ _ _ zero = []                    -- the first n rows of the result, of w samples each
reorder samples w h to_wire (suc n) =
    reorder samples w h to_wire n ++ take w (drop (source h to_wire n * w) samples)
```

`display` is defined on its own, pass by pass, and the contracts of `rank` and `display` say that each undoes the other
on every row below `h`.

```mermaid
flowchart LR
    src["<b>gif_*/src</b><br/>code with contracts"] --> rattle["<b>rattle</b><br/>the compiler"]
    specs["<b>gif_*/specs</b><br/>GIF89a arithmetic"] --> rattle
    stream["<b>gif/src</b><br/>stream code, Rust dialect"] --> rattle
    rattle --> goals["proof goals"]
    goals --> antt{"<b>AnTT</b><br/>the proof checker"}
    proofs["<b>gif_*/proofs</b><br/>answers to the goals"] --> antt
    antt -- "each goal is proved" --> exe["x86-64 executable"]
    antt -- "a goal is open" --> stop["no executable"]
    classDef good fill:#d3f9d8,stroke:#2b8a3e,color:#1b1b1b
    classDef bad fill:#ffe3e3,stroke:#c92a2a,color:#1b1b1b
    class exe good
    class stop bad
```

### What is proved

| Library | Function | Contract |
|:--|:--|:--|
| [`gif_rows`](gif_rows/src/lib.rt) | `rank(h, y)`, `display(h, i)` | `Some (rank h y)` if `y < h`, else `None`, and likewise for `display`. Each result is below `h`, and the other function maps it back |
| | `reorder(samples, w, h, to_wire)` | `Some (reorder samples w h to_wire h)` if the buffer has `w * h` samples, else `None` |
| [`gif_rect`](gif_rect/src/lib.rt) | `area(cols, rows, x, y, w, h)` | `Some (w * h)` exactly when `w` and `h` are above 0, `x + w ≤ cols` and `y + h ≤ rows` |
| | `reserve(left, frames, pixels)` | `Some (left - pixels, frames - 1)` exactly when a frame is left and `pixels ≤ left` |
| [`gif_palette`](gif_palette/src/lib.rt) | `entries(flags)` | 0 if bit 7 is clear, else `2 ^ (flags % 8 + 1)`, which is at most 256 |
| | `check(samples, n)` | Whether every sample is below `n` |
| [`gif_control`](gif_control/src/lib.rt) | `control(method, input, transparent)`, `parse(flags)` | The packed byte of section 23 for methods 0 to 3, and its inverse |
| | `word(lo, hi)`, `split(value)` | `lo + 256 * hi`, and its inverse |

Every program that Bazel builds here, which are the example, the test and the benchmark, is proved to have no undefined
behaviour, with `gif` and weezl-rattle below it: no read or write out of bounds, and no use of freed or uninitialised
memory. [SOUNDNESS.md](SOUNDNESS.md) says exactly what that covers.

### What is only tested

`gif/src` is Rust in Rattle's dialect, with no contracts. A panic there aborts the program, and none happened in any
test. Which blocks the reader accepts, the order in which the writer emits them, how sub-blocks are joined and split,
how LZW is driven and how `Limits` is charged are tested only. So is the agreement with `gif` 0.14.2, beyond the parts
above.

### What the proofs rest on

- **The definitions** in each library's `specs`, and the GIF89a specification as they read it.
- **The contracts.** A proof shows that the code does what they say, not that they say what you want.
- **AnTT**, which checks the proofs, **Rattle's front end** and its Rust dialect, which turn the source into the form
  that the proofs are about, the **machine model** of x86-64 and Linux, and **the build**: Rattle's executable, Bazel
  and its caches. [SOUNDNESS.md](SOUNDNESS.md) has the details.

## What it took

Lines, without comments and blank ones:

| Part | Code | Contracts and specification | Proofs |
|:--|--:|--:|--:|
| `gif_rows` | 47 | 32 | 33 |
| `gif_rect` | 14 | 15 | 6 |
| `gif_palette` | 14 | 12 | 14 |
| `gif_control` | 22 | 18 | 6 |
| `gif`, in Rust's dialect | 516 | | |

The proofs are short because the default tactic closes most goals. `reorder` needed two lemmas: that sample `j` of
`drop k l` is sample `k + j` of `l`, and that sample `j` of row `r` is inside a raster of `h` rows when `r < h` and
`j < w`.

## Design

```mermaid
flowchart TD
    subgraph read["Decoder::read_next_frame"]
        r1["blocks: extensions, control, descriptor"] --> r2["gif_rect::area, reserve"]
        r2 --> r3["gif_palette::entries: local or global table"]
        r3 --> r4["sub-blocks into weezl-rattle's LZW"]
        r4 --> r5["gif_palette::check"]
        r5 --> r6["gif_rows::reorder, if interlaced"]
    end
    subgraph write["Encoder::write_frame"]
        w1["gif_rect::area, reserve"] --> w2["gif_palette::check, gif_control::control"]
        w2 --> w3["gif_rows::reorder, if interlaced"]
        w3 --> w4["weezl-rattle's LZW, bounded by Limits"]
        w4 --> w5["sub-blocks of up to 255 bytes"]
    end
```

The reader holds one frame at a time. It allocates a frame's raster only after its rectangle has been charged to the
budget of samples, and reads bytes only after they have been charged to the budget of bytes. The writer compresses a
whole frame before it writes any of it, so a limit that fails leaves that frame out of the sink.

## API

| Item | What it does |
|:--|:--|
| `Decoder::new(src)`, `with_limits(src, limits)` | Reads the header and the global table |
| `width()`, `height()`, `bg_color()`, `global_palette()` | The logical screen |
| `read_next_frame()` | The next frame, and `Ok(None)` after the trailer |
| `repeat()`, `into_inner()` | The loop count, known after the first frame, and the source |
| `Encoder::new(dst, w, h, global)`, `with_limits(…)` | Writes the header and the global table, which may be empty |
| `set_repeat(repeat)`, `write_frame(&frame)`, `finish()` | The loop count, one frame, and the trailer |
| `Frame` | `left`, `top`, `width`, `height`, `delay`, `dispose`, `needs_user_input`, `transparent`, `interlaced`, `palette`, `buffer` |
| `Limits { bytes, pixels, frames }` | Caps over the whole stream |
| `Error` | `Io`, `Format`, `Unsupported`, `Bounds`, `Palette`, `Raster`, `Limit`, `Failed` |

### What is missing

- Conversion to RGB or RGBA, compositing by disposal method, and quantization of true-color images.
- The plain text extension, which the reader refuses, and keeping comments and other application data, which it skips.
- Async I/O, a reader that resumes after `WouldBlock`, and access to a frame's compressed bytes.
- Proofs of the stream code in `gif/src`.

### How it differs

The API is its own, close to that of `gif` 0.14.2 but not the same: a frame's buffer always holds indices in display
order, and there is no `DecodeOptions`. The reader is stricter than `gif` by default. It refuses a transparent or
background index outside the table, a sample outside the active table, compressed data after the LZW end code, a missing
end code, reserved disposal methods and reserved bits of the control byte, a second control block before one image, and
a stream without any image. The writer always emits GIF89a, sets the background index and the pixel aspect to 0, and
pads tables to a power of two with black.

**Compatibility limit.** With its optional setting `check_lzw_end_code(true)`, `gif` 0.14.2 refuses 18 of the 128 test
streams with `EndCodeNotFound`: the same 18 for the streams of its own writer and for those of this one. Its default
setting, a raw LZW check with weezl 0.1.12, and this reader accept all of them. The tests compare acceptance stream by
stream, and make no claim about other decoders.

## Use it with an AI model

[`skills/gif-rattle`](skills/gif-rattle/SKILL.md) is a skill for Claude Code and other tools that read
[Agent Skills](https://agentskills.io). It tells the model how to add the library to a project, what each function
promises, and what a proof can build on. In Claude Code:

```
/plugin marketplace add jiayaoqijia/gif-rattle
/plugin install gif-rattle@gif-rattle
```

Or copy the folder into your tool's folder of skills:

```bash
cp -r skills/gif-rattle ~/.claude/skills/
```

Then ask for what you need, for example:

> Write each step of this simulation as a frame of a looping GIF, and read the file back to check it.

Rattle's own [two skills](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/skills)
help with the language and its proofs, so install them too.

## Layout

```
gif/                the reader and the writer, in Rust's dialect
gif_rows/           interlace order and the reordering of rows: src, specs, proofs
gif_rect/           rectangles and budgets
gif_palette/        color tables
gif_control/        the graphics control block and little-endian words
example/            the program above
tests/oracle/       writes and checks the test streams with gif 0.14.2 and weezl 0.1.12
tests/vector_test/  reads them here and writes them again
bench/              the benchmark, and bench/rust for the crate
evidence/           the planted bugs
```

## Tests

The [oracle](tests/oracle/src/main.rs) writes 128 streams with `gif` 0.14.2: 512 frames, over eight sizes of global
table, with local tables, interlacing, every disposal method, transparency and loop counts. The
[vector test](tests/vector_test/src/main.rs) reads each stream in chunks of four sizes, which makes 2,048 replays,
compares every frame and its fields, and writes the frames again through a sink that takes one byte at a time. The
oracle then reads those with `gif`, checks each frame's compressed data with weezl 0.1.12 down to the end code, and
compares acceptance in `gif`'s strict mode. On Linux, from a fresh clone:

```
128 GIF streams, 2048 short-read frame replays
512 passed, 0 failed
strict GIF streaming [both rejected, reference only accepted, port only accepted, both accepted] [18, 0, 0, 110]
raw LZW end markers and exact wire pixels checked for both writers
upstream read back 512 frames from 128 GIF streams
```

### Planted bugs

A contract that is too weak can still be proved. So bugs were planted in the proved libraries, one at a time, and the
build had to refuse each with a goal of the contract left open, or a proof that fails over a value. Two reviews planted
them independently, and 14 count: 8 in the first and 6 in the second, with at least one in each function that has a
contract but `check` and `split`. [`evidence/controls.tsv`](evidence/controls.tsv) lists each change and the goal that
stayed open. The second review planted 6 more, which the build also refused, but only at a loop invariant or at a
cast, so they are not counted: four in `reorder`, one in `check` and one in `split`. A harmless twin, `j = j + 1` for
`j += 1` in `reorder`, was accepted. After each, the originals were restored and built again with exit status 0.

## Benchmarks

Time per 256 × 256 frame of 16 colors in runs of 1 to 24 samples, eight frames per stream, and the lower the better.
`Rust` is `gif` 0.14.2, compiled by rustc 1.97 with LTO. Rattle always assumes a processor with AVX2, and the last
column lets rustc assume it too.

| Call | This crate | Rust | Rust with AVX2 |
|:--|--:|--:|--:|
| `write_frame` | 7.20 ms | **1.18 ms** | 1.19 ms |
| `read_next_frame` | 423 µs | **161 µs** | 161 µs |
| `write_frame`, interlaced | 7.27 ms | | |
| `read_next_frame`, interlaced | 430 µs | | |

These are the best of 25 runs, three times, on a shared cloud machine (AMD EPYC 7B12). Both writers emit the same
61,378 bytes for the stream. This port is slower in both directions, and much slower to write. Nearly all of the time
is spent in LZW, which is weezl-rattle's, and this repository doesn't change it. The crate's writer takes interlaced
rows already in the order of the wire, so it has no interlaced row. `bazel-bin/bench/bench` and `cargo run --release`
in `bench/rust` run the two programs.

## FAQ

### Is the whole decoder proved?

No. The arithmetic of the format and the steps of LZW are proved, and the rest is proved free of undefined behaviour
and tested. A
stream that makes the reader return a wrong frame without breaking memory safety is possible in principle, and only the
tests speak against it.

### Is it ready for production?

No. See the warning at the top, and [SECURITY.md](SECURITY.md).

### Can I use it from Rust or C?

Not directly. Rattle builds Rattle programs, and `gif/src` is Rust only in Rattle's dialect. A Rust program can keep
using `gif`.

### How much memory does it need?

About two rasters for an interlaced frame and one for the others, plus the color tables. The writer also holds a
frame's compressed bytes. `Limits` bounds the samples and the bytes, not the memory itself.

### Why is there no CI badge?

Checking the proofs needs a large Linux machine, so there is no CI. The quickstart is what a reviewer runs.

## Security

Please report security problems privately, as [SECURITY.md](SECURITY.md) says, and not in a public issue. RustSec lists
no advisory for `gif`.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License and credits

GPL-3.0-only, see [LICENSE](LICENSE). The crate `gif` is by nwin and the image-rs developers, under MIT or Apache 2.0.
[THIRD_PARTY.md](THIRD_PARTY.md) lists what this port follows from it, and the GIF89a specification. LZW comes from
weezl-rattle, under GPL-3.0-only. Rattle is by Anthropic.
