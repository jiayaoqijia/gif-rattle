// Copyright 2026 The gif-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only

// Writes and reads eight 256 × 256 frames of 16 colors. bench/rust times the same work with the crate `gif`.
use gif::{Decoder, Encoder, Frame};
use std::hint::black_box;
use std::time::Instant;

const SIDE: u16 = 256;
const FRAMES: usize = 8;
const RUNS: usize = 25;

// Runs of one color, 1 to 24 samples long, like a simple drawing.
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
    for interlaced in [false, true] {
        let frames: Vec<Frame> = (0..FRAMES as u32)
            .map(|i| Frame { width: SIDE, height: SIDE, interlaced, buffer: image(i), ..Frame::default() })
            .collect();
        let mut bytes = Vec::new();
        let mut best = u64::MAX;
        for _ in 0..RUNS {
            let start = Instant::now();
            let mut writer = match Encoder::new(Vec::new(), SIDE, SIDE, &palette) {
                Ok(writer) => writer,
                Err(_) => return,
            };
            for frame in &frames {
                if writer.write_frame(black_box(frame)).is_err() {
                    return;
                }
            }
            bytes = match writer.finish() {
                Ok(bytes) => bytes,
                Err(_) => return,
            };
            best = best.min(start.elapsed().as_nanos() as u64);
        }
        report(if interlaced { "write, interlaced" } else { "write" }, best);
        let mut best = u64::MAX;
        for _ in 0..RUNS {
            let start = Instant::now();
            let mut reader = match Decoder::new(black_box(bytes.as_slice())) {
                Ok(reader) => reader,
                Err(_) => return,
            };
            let mut n = 0;
            while let Ok(Some(frame)) = reader.read_next_frame() {
                black_box(&frame);
                n += 1;
            }
            if n != FRAMES {
                return;
            }
            best = best.min(start.elapsed().as_nanos() as u64);
        }
        report(if interlaced { "read, interlaced" } else { "read" }, best);
        println!("{:<24} {:>8} bytes", "stream", bytes.len());
    }
}
