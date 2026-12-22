// Copyright 2026 The gif-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Reference streams and display-order samples generated independently of the port.
use gif::{DecodeOptions, DisposalMethod, Encoder, Frame, Repeat};
use std::{
    borrow::Cow,
    io::{self, Read, Write},
};

fn palette(n: usize, salt: usize) -> Vec<u8> {
    (0..3 * n).map(|i| (i * 37 + salt) as u8).collect()
}
fn wire(frame: &Frame<'_>) -> Vec<u8> {
    let mut data = Vec::new();
    let w = frame.width as usize;
    // GIF89a Appendix E. The upstream writer takes the rows in wire order.
    for (first, step) in [(0, 8), (4, 8), (2, 4), (1, 2)] {
        for y in (first..frame.height as usize).step_by(step) {
            data.extend_from_slice(&frame.buffer[y * w..(y + 1) * w]);
        }
    }
    data
}

fn put(out: &mut impl Write, n: usize) {
    out.write_all(&(n as u32).to_le_bytes()).unwrap();
}
fn bytes(out: &mut impl Write, data: &[u8]) {
    put(out, data.len());
    out.write_all(data).unwrap();
}

// Exercise the optional strict streaming mode independently of the default
// path. Compare it against the upstream encoder on the same frames.
fn strict(data: &[u8]) -> bool {
    let mut opt = DecodeOptions::new();
    opt.check_frame_consistency(true);
    opt.check_lzw_end_code(true);
    let mut dec = opt.read_info(data).unwrap();
    loop {
        match dec.read_next_frame() {
            Ok(Some(_)) => continue,
            Ok(None) => return true,
            Err(gif::DecodingError::EndCodeNotFound) => return false,
            Err(e) => panic!("{e:?}"),
        }
    }
}

// Give the raw upstream LZW decoder room past the expected pixels to
// consume the end marker. Require a complete code stream for every frame.
fn raw(data: &[u8], frames: &[Frame<'_>]) {
    let mut opt = DecodeOptions::new();
    opt.skip_frame_decoding(true);
    let mut dec = opt.read_info(data).unwrap();
    for f in frames {
        let compressed = dec.read_next_frame().unwrap().unwrap();
        assert_eq!(compressed.interlaced, f.interlaced);
        let (&size, src) = compressed.buffer.split_first().unwrap();
        let mut decoder = weezl::decode::Decoder::new(weezl::BitOrder::Lsb, size);
        let mut pixels = vec![0; f.buffer.len() + 1];
        let (mut i, mut n) = (0, 0);
        loop {
            let r = decoder.decode_bytes(&src[i..], &mut pixels[n..]);
            i += r.consumed_in;
            n += r.consumed_out;
            match r.status.unwrap() {
                weezl::LzwStatus::Done => break,
                weezl::LzwStatus::Ok => assert!(r.consumed_in + r.consumed_out > 0),
                _ => panic!("missing end code"),
            }
        }
        assert_eq!((i, n), (src.len(), f.buffer.len()));
        pixels.truncate(n);
        assert_eq!(
            pixels,
            if f.interlaced {
                wire(f)
            } else {
                f.buffer.to_vec()
            }
        );
    }
    assert!(dec.read_next_frame().unwrap().is_none());
}
fn main() {
    let mut strict_results = [0usize; 4];
    let check = std::env::args().nth(1).as_deref() == Some("check");
    let mut input = io::BufReader::new(io::stdin().lock());
    let mut out = io::BufWriter::new(io::stdout().lock());
    let (mut streams, mut count) = (0, 0);
    for bits in 1..=8 {
        let n = 1usize << bits;
        let global = palette(n, bits);
        for h in [1u16, 2, 3, 4, 5, 6, 7, 8, 9, 10, 15, 16, 17, 25, 31, 33] {
            let width = if h == 33 { 73u16 } else { 9 };
            let cols = width + 2;
            let rows = h + 2;
            let repeat = match streams % 4 {
                0 => Repeat::Infinite,
                1 => Repeat::Finite(1),
                2 => Repeat::Finite(65535),
                _ => Repeat::Finite(0),
            };
            let mut frames = Vec::new();
            for j in 0..4 {
                let local = match j {
                    1 => Some(palette(4, 73)),
                    2 => Some(palette(256, 151)),
                    _ => None,
                };
                let colors = local.as_ref().map_or(n, |p| p.len() / 3);
                let mut rng = 0x1234ab91u32;
                let values: Vec<u8> = (0..width as usize * h as usize)
                    .map(|i| {
                        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                        (if i == 0 {
                            colors - 1
                        } else {
                            (rng >> 16) as usize % colors
                        }) as u8
                    })
                    .collect();
                frames.push(Frame {
                    left: [0, 1, 2, 1][j],
                    top: [1, 0, 2, 1][j],
                    width,
                    height: h,
                    delay: [0, 1, 0x3412, 65535][j],
                    dispose: DisposalMethod::from_u8(j as u8).unwrap(),
                    needs_user_input: j % 2 == 1,
                    transparent: if j == 0 {
                        None
                    } else {
                        Some((colors - 1) as u8)
                    },
                    interlaced: j >= 2,
                    palette: local,
                    buffer: Cow::Owned(values),
                });
            }
            let mut enc = Encoder::new(Vec::new(), cols, rows, &global).unwrap();
            enc.set_repeat(repeat).unwrap();
            for f in &frames {
                let mut packed = f.clone();
                if f.interlaced {
                    packed.buffer = Cow::Owned(wire(f));
                }
                enc.write_frame(&packed).unwrap();
            }
            let reference = enc.into_inner().unwrap();
            if check {
                let mut len = [0; 4];
                input.read_exact(&mut len).unwrap();
                let mut data = vec![0; u32::from_le_bytes(len) as usize];
                input.read_exact(&mut data).unwrap();
                let mut opt = DecodeOptions::new();
                opt.check_frame_consistency(true);
                raw(&data, &frames);
                raw(&reference, &frames);
                let a = strict(&data);
                let b = strict(&reference);
                assert_eq!(a, b, "strict streaming mismatch in stream {streams}");
                strict_results[2 * (a as usize) + (b as usize)] += 1;
                let mut dec = opt.read_info(&data[..]).unwrap();
                assert_eq!((dec.width(), dec.height()), (cols, rows));
                assert_eq!(dec.global_palette(), Some(global.as_slice()));
                assert_eq!(dec.repeat(), repeat);
                for f in &frames {
                    let got = dec.read_next_frame().unwrap().unwrap();
                    assert_eq!(
                        (got.width, got.height, got.left, got.top),
                        (f.width, f.height, f.left, f.top)
                    );
                    assert_eq!(
                        (
                            got.delay,
                            got.dispose,
                            got.transparent,
                            got.needs_user_input
                        ),
                        (f.delay, f.dispose, f.transparent, f.needs_user_input)
                    );
                    assert_eq!(got.palette, f.palette);
                    assert_eq!(got.buffer, f.buffer);
                }
                assert!(dec.read_next_frame().unwrap().is_none());
            } else {
                bytes(&mut out, &reference);
                for k in [
                    cols as usize,
                    rows as usize,
                    match repeat {
                        Repeat::Finite(n) => n as usize,
                        Repeat::Infinite => 65536,
                    },
                ] {
                    put(&mut out, k);
                }
                bytes(&mut out, &global);
                put(&mut out, frames.len());
                for f in &frames {
                    for k in [
                        f.left as usize,
                        f.top as usize,
                        f.width as usize,
                        f.height as usize,
                        f.delay as usize,
                        f.dispose as usize,
                        f.needs_user_input as usize,
                        f.transparent.map_or(256, |c| c as usize),
                        f.interlaced as usize,
                    ] {
                        put(&mut out, k);
                    }
                    bytes(&mut out, f.palette.as_deref().unwrap_or_default());
                    bytes(&mut out, &f.buffer);
                }
            }
            streams += 1;
            count += frames.len();
        }
    }
    assert_eq!((streams, count), (128, 512));
    if check {
        assert_eq!(input.read(&mut [0]).unwrap(), 0);
        writeln!(&mut out, "strict GIF streaming [both rejected, reference only accepted, port only accepted, both accepted] {strict_results:?}").unwrap();
        writeln!(
            &mut out,
            "raw LZW end markers and exact wire pixels checked for both writers"
        )
        .unwrap();
        writeln!(
            &mut out,
            "upstream read back {count} frames from {streams} GIF streams"
        )
        .unwrap();
    }
    out.flush().unwrap();
}
