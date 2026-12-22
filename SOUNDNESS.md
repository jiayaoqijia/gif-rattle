# What the proofs show

Rattle checks a proof about each program that it builds. This page says what the proofs here claim, what they rest on
and what they leave open. Rattle's own [threat
model](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md)
has the details.

## What is proved

**Interlacing puts every row where GIF89a says.** `gif_rows::rank` and `display` compute appendix E's four passes, each
with a contract that gives the exact result from [`gif_rows/specs/Lib.antt`](gif_rows/specs/Lib.antt) and says that
the two undo each other below the height. `gif_rows::reorder` returns exactly `reorder samples w h to_wire h` of that
file, row after row, for a buffer of `w * h` samples, and `None` for any other length. Both the reader and the writer
reorder interlaced frames with it.

**Rectangles, budgets, tables and the control block are exact.** `gif_rect::area` accepts exactly the nonempty
rectangles inside the screen, and gives their size. `gif_rect::reserve` takes exactly one frame and that many samples
from the budgets, or refuses. `gif_palette::entries` gives the size of a color table from its flags, at most 256, and
`check` says whether every sample is below a number of colors. `gif_control` packs and unpacks the control byte and
little-endian words, each with a proved inverse. The definitions are in each library's `specs` folder.

**The steps of LZW are proved in
[weezl-rattle](https://github.com/jiayaoqijia/weezl-rattle/tree/27ef6d3fde43fc1481841620fa43e00e3c0ed7b5)**: the
dictionary, one step of the encoder and of the decoder, and the packing of codes into bits. Its loop over a stream is in
Rust's dialect, like `gif/src`, and tested. Its own SOUNDNESS.md says what that covers.

**Every program that Bazel builds here has no undefined behaviour, whatever its input.** Those are the ones in
`example`, `tests/vector_test` and `bench`. None reads or writes out of bounds, or uses freed or uninitialised memory.

- The proof covers a program with every crate below it: `gif`, the four proved libraries, weezl-rattle and Rattle's
  standard library.
- It reaches down to the x86-64 executable.
- No crate here has `unsafe` code, calls foreign code, sets `proved = False`, lists modules as `unproved` or adds an
  axiom.

A program of yours that uses the library needs its own build, and gets its own proof.

## What is not proved

| Question | What there is instead |
|:--|:--|
| Does the reader give the frames that the stream holds? | The parts above are proved. How blocks are parsed, how sub-blocks are joined into LZW, and which streams are refused, are Rust in Rattle's dialect with no contract. 512 frames from `gif` 0.14.2 are compared, read in four chunk sizes |
| Does the writer emit a stream that holds its frames? | Tested: `gif` 0.14.2 reads back all 512 frames, and weezl 0.1.12 checks every frame's compressed data on its own |
| Does `gif/src` ever panic? | Nothing proves that it doesn't. In the dialect a panic, such as an overflow, aborts the program, and that is safe. None happened in the tests |
| Are `Limits` charged exactly? | Only the frame and sample budgets of `gif_rect::reserve` are proved. The byte budget is tested |
| Does the reader accept what other decoders accept? | No. It is stricter, and the README lists how. With `check_lzw_end_code(true)`, `gif` 0.14.2 refuses 18 of the 128 test streams from either writer, and this reader accepts them |
| Is it fast? | [Benchmarks](README.md#benchmarks), and nothing is proved |
| Can a program run out of memory or stack? | Nothing. Either one ends the program, and the theorem allows that |

## What the proofs rest on

- **The definitions** in `gif_rows/specs`, `gif_rect/specs`, `gif_palette/specs` and `gif_control/specs`, and the
  [GIF89a specification](https://www.w3.org/Graphics/GIF/spec-gif89a.txt) as they read it.
- **The contracts.** A proof shows that the code does what they say, not that they say what you want.
- **AnTT**, which checks the proofs. It is new.
- **Rattle's front end**, which turns the source into the form that the proofs are about, with the desugaring of the
  Rust dialect that `gif/src` is written in. It isn't proved correct, and is known to compile some programs wrongly.
  Such a program still gets its proof, but of something other than what the source says. The tests run a program that
  was proved, so they would show a wrong result.
- **The definitions**: what that form means, the logic, and the contracts of the standard library.
- **The machine model**: an x86-64-v3 processor and Linux, as Rattle describes them.
- **The build**: Rattle's own executable, Bazel and its caches.

## Known problems

- Rattle is a research preview. Its authors list known holes, such as stale proof caches, and expect more.
- The proofs were checked with commit `3237c1496` of Rattle only, and on one kind of machine.

## Check it yourself

The [quickstart](README.md#quickstart) has the steps. Trust Bazel's exit status: `bazel build //...` ends with 0 only
if every proof was accepted. If any axiom was used, Rattle prints it and lists it in `NAME.verdict.axioms`. There
should be none.
