// Copyright 2026 The gif-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
use gif::{Decoder, DisposalMethod, Encoder, Error, Frame, Limits, Repeat};
use std::io::{self, Cursor, Read, Write};

struct Chunk<T>(T, usize);
impl<T: Read> Read for Chunk<T> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.1.min(b.len());
        self.0.read(&mut b[..n])
    }
}
impl<T: Write> Write for Chunk<T> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.write(&b[..self.1.min(b.len())])
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

fn scalar() {
    for f in 0u8..=255 {
        assert_eq!(
            gif_palette::entries(f),
            if f < 128 { 0 } else { 2u16 << (f & 7) }
        );
        if f >= 16 {
            assert!(gif_control::parse(f).is_none());
        } else {
            let (m, u, t) = gif_control::parse(f).unwrap();
            assert_eq!((m, u, t), (f >> 2, f & 2 != 0, f & 1 != 0));
            assert_eq!(gif_control::control(m, u, t), Some(f));
        }
    }
    for n in 0..=65535u16 {
        let [lo, hi] = n.to_le_bytes();
        assert_eq!(gif_control::word(lo, hi), n);
        assert_eq!(gif_control::split(n), (lo, hi));
    }
    for h in (0u16..=128).chain([65534, 65535]) {
        let mut i = 0;
        for (start, step) in [(0, 8), (4, 8), (2, 4), (1, 2)] {
            for y in (start..h).step_by(step) {
                assert_eq!(gif_rows::display(h, i), Some(y));
                assert_eq!(gif_rows::rank(h, y), Some(i));
                i += 1;
            }
        }
        assert_eq!(i, h);
        assert_eq!(gif_rows::rank(h, h), None);
        assert_eq!(gif_rows::display(h, h), None);
    }
    assert_eq!(
        gif_rect::area(65535, 65535, 0, 0, 65535, 65535),
        Some(4294836225)
    );
    assert_eq!(gif_rect::area(65535, 1, 65535, 0, 1, 1), None);
    assert_eq!(gif_rect::area(1, 65535, 0, 65535, 1, 1), None);
    assert_eq!(gif_rect::area(1, 1, 0, 0, 0, 1), None);
    assert_eq!(gif_rect::reserve(1, 1, 1), Some((0, 0)));
    assert_eq!(gif_rect::reserve(1, 0, 1), None);
    assert_eq!(gif_rect::reserve(0, 1, 1), None);
}

fn accepts(s: &[u8]) -> bool {
    let Ok(mut d) = Decoder::new(s) else {
        return false;
    };
    loop {
        match d.read_next_frame() {
            Ok(Some(_)) => (),
            Ok(None) => return true,
            Err(_) => {
                assert!(matches!(d.read_next_frame(), Err(Error::Failed)));
                return false;
            }
        }
    }
}

fn boundaries() {
    let f = Frame {
        width: 1,
        height: 1,
        delay: 31,
        transparent: Some(0),
        buffer: vec![0],
        ..Frame::default()
    };
    let global = [10, 20, 30];
    let mut e = Encoder::new(Vec::new(), 1, 1, &global).unwrap();
    e.write_frame(&f).unwrap();
    let bytes = e.finish().unwrap();
    assert_eq!(bytes.len(), 43);
    assert_eq!(&bytes[13..19], &[10, 20, 30, 0, 0, 0]);
    assert_eq!(&bytes[37..], &[2, 2, 0x44, 1, 0, 0x3b]);
    assert!(accepts(&bytes));
    for end in 0..bytes.len() {
        assert!(!accepts(&bytes[..end]));
    }
    for (at, b) in [
        (0, 0),
        (6, 0),
        (11, 2),
        (21, 3),
        (22, 16),
        (25, 2),
        (26, 1),
        (28, 1),
        (30, 1),
        (32, 0),
        (34, 0),
        (36, 8),
        (37, 0),
        (37, 1),
        (37, 9),
        (38, 1),
        (39, 0x54),
        (40, 0),
        (41, 1),
        (42, 0),
    ] {
        let mut copy = bytes.clone();
        copy[at] = b;
        assert!(!accepts(&copy), "offset {at} changed to {b}");
    }
    let mut split = bytes.clone();
    split[38] = 1;
    split.insert(40, 1);
    assert!(accepts(&split));
    let mut excess = bytes.clone();
    excess[38] = 3;
    excess.insert(41, 0);
    assert!(!accepts(&excess));
    let mut doubled = bytes[..42].to_vec();
    doubled.extend_from_slice(&bytes[27..]);
    let mut d = Decoder::new(&doubled[..]).unwrap();
    assert_eq!(d.read_next_frame().unwrap(), Some(f.clone()));
    let plain = d.read_next_frame().unwrap().unwrap();
    assert_eq!((plain.transparent, plain.delay), (None, 0));
    let mut comment = bytes.clone();
    comment.splice(27..27, *b"\x21\xfe\x03xyz\0");
    assert_eq!(
        Decoder::new(&comment[..])
            .unwrap()
            .read_next_frame()
            .unwrap(),
        Some(f.clone())
    );
    for (frames, pixels) in [(2, 1), (1, 2)] {
        let mut d = Decoder::with_limits(
            &doubled[..],
            Limits {
                bytes: doubled.len(),
                pixels,
                frames,
            },
        )
        .unwrap();
        assert!(d.read_next_frame().unwrap().is_some());
        assert!(matches!(d.read_next_frame(), Err(Error::Limit)));
    }
    let mut tail = bytes.clone();
    tail.extend_from_slice(b"trailing");
    let exact = Limits {
        frames: 1,
        pixels: 1,
        bytes: bytes.len(),
    };
    let mut d = Decoder::with_limits(&tail[..], exact).unwrap();
    assert_eq!(d.read_next_frame().unwrap(), Some(f.clone()));
    assert!(d.read_next_frame().unwrap().is_none());
    assert!(d.read_next_frame().unwrap().is_none());
    assert_eq!(d.into_inner(), b"trailing");
    let short = Limits { bytes: 42, ..exact };
    let mut d = Decoder::with_limits(&bytes[..], short).unwrap();
    d.read_next_frame().unwrap();
    assert!(matches!(d.read_next_frame(), Err(Error::Limit)));
    let mut e = Encoder::with_limits(Vec::new(), 1, 1, &global, short).unwrap();
    assert!(matches!(e.write_frame(&f), Err(Error::Limit)));
    let mut e = Encoder::with_limits(Vec::new(), 1, 1, &global, exact).unwrap();
    assert!(matches!(
        e.write_frame(&Frame {
            buffer: vec![1],
            ..f.clone()
        }),
        Err(Error::Palette)
    ));
    assert!(matches!(
        e.write_frame(&Frame {
            transparent: Some(1),
            ..f.clone()
        }),
        Err(Error::Palette)
    ));
    e.write_frame(&f).unwrap();
    assert!(matches!(e.write_frame(&f), Err(Error::Limit)));
    assert_eq!(e.finish().unwrap(), bytes);
    for colors in [1, 3, 256] {
        let mut e = Encoder::new(Vec::new(), 1, 1, &[]).unwrap();
        assert!(matches!(e.write_frame(&f), Err(Error::Palette)));
        let mut local = Frame {
            palette: Some(vec![37; colors * 3]),
            ..f.clone()
        };
        if colors < 256 {
            local.buffer[0] = colors as u8;
            assert!(matches!(e.write_frame(&local), Err(Error::Palette)));
        }
        local.buffer[0] = (colors - 1) as u8;
        e.write_frame(&local).unwrap();
        let wire = e.finish().unwrap();
        let mut d = Decoder::new(&wire[..]).unwrap();
        assert_eq!(d.global_palette(), None);
        let got = d.read_next_frame().unwrap().unwrap();
        assert_eq!(got.buffer, local.buffer);
        assert_eq!(
            got.palette.unwrap().len(),
            colors.max(2).next_power_of_two() * 3
        );
    }
    let mut e = Encoder::new(Cursor::new([0u8; 21]), 1, 1, &global).unwrap();
    assert!(matches!(e.write_frame(&f), Err(Error::Io(_))));
    assert!(matches!(e.write_frame(&f), Err(Error::Failed)));
    assert!(matches!(e.finish(), Err(Error::Failed)));
}

fn num(b: &mut &[u8]) -> u32 {
    let (s, r) = b.split_at(4);
    *b = r;
    u32::from_le_bytes(s.try_into().unwrap())
}
fn data<'a>(b: &mut &'a [u8]) -> &'a [u8] {
    let n = num(b) as usize;
    let (s, r) = b.split_at(n);
    *b = r;
    s
}
fn frame(b: &mut &[u8]) -> Frame {
    let left = num(b) as u16;
    let top = num(b) as u16;
    let width = num(b) as u16;
    let height = num(b) as u16;
    let delay = num(b) as u16;
    let dispose = [
        DisposalMethod::Any,
        DisposalMethod::Keep,
        DisposalMethod::Background,
        DisposalMethod::Previous,
    ][num(b) as usize];
    let needs_user_input = num(b) != 0;
    let transparent = u8::try_from(num(b)).ok();
    let interlaced = num(b) != 0;
    let p = data(b);
    let palette = if p.is_empty() { None } else { Some(p.to_vec()) };
    Frame {
        left,
        top,
        width,
        height,
        delay,
        dispose,
        needs_user_input,
        transparent,
        interlaced,
        palette,
        buffer: data(b).to_vec(),
    }
}

fn main() {
    scalar();
    boundaries();
    let src = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut b = src.as_slice();
    let mut output = Vec::new();
    let (mut streams, mut count) = (0, 0);
    while !b.is_empty() {
        let encoded = data(&mut b);
        let w = num(&mut b) as u16;
        let h = num(&mut b) as u16;
        let repeat = match num(&mut b) {
            65536 => Repeat::Infinite,
            n => Repeat::Finite(n as u16),
        };
        let palette = data(&mut b);
        let frames: Vec<_> = (0..num(&mut b)).map(|_| frame(&mut b)).collect();
        for size in [1, 3, 255, 4096] {
            let mut d = Decoder::new(Chunk(encoded, size)).unwrap();
            assert_eq!((d.width(), d.height()), (w, h));
            assert_eq!(d.global_palette(), Some(palette));
            for f in &frames {
                assert_eq!(d.read_next_frame().unwrap().as_ref(), Some(f));
                assert_eq!(d.repeat(), repeat);
            }
            assert!(d.read_next_frame().unwrap().is_none());
            assert!(d.into_inner().0.is_empty());
        }
        let mut e = Encoder::new(Chunk(Vec::new(), 1), w, h, palette).unwrap();
        e.set_repeat(repeat).unwrap();
        for f in &frames {
            e.write_frame(f).unwrap();
        }
        let wire = e.finish().unwrap().0;
        let mut d = Decoder::new(&wire[..]).unwrap();
        for f in &frames {
            assert_eq!(d.read_next_frame().unwrap().as_ref(), Some(f));
        }
        assert!(d.read_next_frame().unwrap().is_none());
        output.extend_from_slice(&(wire.len() as u32).to_le_bytes());
        output.extend_from_slice(&wire);
        streams += 1;
        count += frames.len();
    }
    assert_eq!((streams, count), (128, 512));
    std::fs::write(std::env::args().nth(2).unwrap(), output).unwrap();
    println!(
        "{streams} GIF streams, {} short-read frame replays",
        count * 4
    );
    println!("{count} passed, 0 failed");
}
