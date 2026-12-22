// Copyright 2026 The gif-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only

// The benchmark of bench/src/main.rs, with the crate `gif`. Its writer takes interlaced rows in wire order, so the
// interlaced case is not timed here.
use gif::{ColorOutput, DecodeOptions, Encoder, Frame};
use std::borrow::Cow;
use std::hint::black_box;
use std::time::Instant;

const SIDE: u16 = 256;
const FRAMES: usize = 8;
const RUNS: usize = 25;

fn image(salt: u32) -> Vec<u8> {
    let mut state: u32 = 20261222 ^ salt;
    let len = SIDE as usize * SIDE as usize;
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
        state = state.wrapping_mul(1103515245).wrapping_add(12345);
        let run = 1 + (state >> 16) % 24;
        let color = ((state >> 8) % 16) as u8;
        for _ in 0..run {
            if out.len() < len {
                out.push(color);
            }
        }
    }
    out
}

fn report(name: &str, best: u64) {
    let tenths = best * 10 / FRAMES as u64 / 1000;
    println!("{:<24} {:>6}.{} µs per frame", name, tenths / 10, tenths % 10);
}

fn main() {
    let mut palette = Vec::new();
    for i in 0..16u8 {
        palette.extend_from_slice(&[i * 16, 255 - i * 16, i * 8]);
    }
    let images: Vec<Vec<u8>> = (0..FRAMES as u32).map(image).collect();
    let mut bytes = Vec::new();
    let mut best = u64::MAX;
    for _ in 0..RUNS {
        let start = Instant::now();
        let mut writer = Encoder::new(Vec::new(), SIDE, SIDE, &palette).unwrap();
        for buffer in &images {
            let frame = Frame { width: SIDE, height: SIDE, buffer: Cow::Borrowed(buffer), ..Frame::default() };
            writer.write_frame(black_box(&frame)).unwrap();
        }
        bytes = writer.into_inner().unwrap();
        best = best.min(start.elapsed().as_nanos() as u64);
    }
    report("write", best);
    let mut best = u64::MAX;
    for _ in 0..RUNS {
        let start = Instant::now();
        let mut opt = DecodeOptions::new();
        opt.set_color_output(ColorOutput::Indexed);
        let mut reader = opt.read_info(black_box(bytes.as_slice())).unwrap();
        let mut n = 0;
        while let Some(frame) = reader.read_next_frame().unwrap() {
            black_box(&frame);
            n += 1;
        }
        assert_eq!(n, FRAMES);
        best = best.min(start.elapsed().as_nanos() as u64);
    }
    report("read", best);
    println!("{:<24} {:>8} bytes", "stream", bytes.len());
}
