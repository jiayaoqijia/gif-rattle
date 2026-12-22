// Copyright 2026 The gif-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
use super::{Error, Frame, Limits, Repeat, Result};
use std::io::Write;
use weezl::{encode, BitOrder};

fn word(dst: &mut Vec<u8>, n: u16) {
    let (lo, hi) = gif_control::split(n);
    dst.extend_from_slice(&[lo, hi]);
}

fn table(rgb: &[u8]) -> Result<(u16, u8)> {
    if rgb.is_empty() || rgb.len() > 768 || rgb.len() % 3 != 0 {
        return Err(Error::Palette);
    }
    let colors = (rgb.len() / 3) as u16;
    let bits = colors.max(2).next_power_of_two().trailing_zeros() as u8;
    Ok((colors, 0x80 | (bits - 1)))
}
fn append(dst: &mut Vec<u8>, rgb: &[u8], flags: u8) {
    let end = dst.len() + 3 * gif_palette::entries(flags) as usize;
    dst.extend_from_slice(rgb);
    dst.resize(end, 0);
}

/// Frame-at-a-time GIF89a output. Call finish to emit the trailer and flush.
pub struct Encoder<W> {
    dst: W,
    limits: Limits,
    width: u16,
    height: u16,
    global: u16,
    repeated: bool,
    started: bool,
    failed: bool,
}

impl<W: Write> Encoder<W> {
    pub fn new(dst: W, width: u16, height: u16, global: &[u8]) -> Result<Self> {
        Self::with_limits(dst, width, height, global, Limits::default())
    }
    pub fn with_limits(
        mut dst: W,
        width: u16,
        height: u16,
        global: &[u8],
        mut limits: Limits,
    ) -> Result<Self> {
        if width == 0 || height == 0 {
            return Err(Error::Bounds);
        }
        let (colors, flags) = if global.is_empty() {
            (0, 0)
        } else {
            table(global)?
        };
        let mut bytes = b"GIF89a".to_vec();
        word(&mut bytes, width);
        word(&mut bytes, height);
        bytes.extend_from_slice(&[flags | 0x70, 0, 0]);
        append(&mut bytes, global, flags);
        // Reserve the trailer now, before emitting any data.
        limits.bytes = limits
            .bytes
            .checked_sub(bytes.len() + 1)
            .ok_or(Error::Limit)?;
        dst.write_all(&bytes)?;
        Ok(Self {
            dst,
            limits,
            width,
            height,
            global: colors,
            repeated: false,
            started: false,
            failed: false,
        })
    }
    pub fn set_repeat(&mut self, repeat: Repeat) -> Result<()> {
        if self.failed {
            return Err(Error::Failed);
        }
        if self.started || self.repeated {
            return Err(Error::Format);
        }
        let count = match repeat {
            Repeat::Finite(0) => return Ok(()),
            Repeat::Finite(n) => n,
            Repeat::Infinite => 0,
        };
        let mut bytes = b"\x21\xff\x0bNETSCAPE2.0\x03\x01".to_vec();
        word(&mut bytes, count);
        bytes.push(0);
        self.limits.bytes = self
            .limits
            .bytes
            .checked_sub(bytes.len())
            .ok_or(Error::Limit)?;
        self.failed = true;
        self.dst.write_all(&bytes)?;
        self.repeated = true;
        self.failed = false;
        Ok(())
    }

    pub fn write_frame(&mut self, frame: &Frame) -> Result<()> {
        if self.failed {
            return Err(Error::Failed);
        }
        let count = frame.area(self.width, self.height)?;
        if count as usize != frame.buffer.len() {
            return Err(Error::Raster);
        }
        let mut limits = self.limits;
        limits.reserve(count)?;
        let (colors, flags) = match frame.palette.as_deref() {
            Some(rgb) => table(rgb)?,
            None => (self.global, 0),
        };
        frame.validate(colors)?;
        let control = gif_control::control(
            frame.dispose as u8,
            frame.needs_user_input,
            frame.transparent.is_some(),
        )
        .ok_or(Error::Format)?;
        let mut header = vec![0x21, 0xf9, 4, control];
        word(&mut header, frame.delay);
        header.extend_from_slice(&[frame.transparent.unwrap_or(0), 0, 0x2c]);
        for n in [frame.left, frame.top, frame.width, frame.height] {
            word(&mut header, n);
        }
        header.push(flags | if frame.interlaced { 0x40 } else { 0 });
        if let Some(rgb) = &frame.palette {
            append(&mut header, rgb, flags);
        }
        let size = colors.max(4).next_power_of_two().trailing_zeros() as u8;
        header.push(size);
        limits.bytes = limits
            .bytes
            .checked_sub(header.len() + 1)
            .ok_or(Error::Limit)?;
        let reordered;
        let raster = if frame.interlaced {
            reordered = frame.rearrange(true)?;
            reordered.as_slice()
        } else {
            frame.buffer.as_slice()
        };
        let compressed =
            encode::Encoder::new(BitOrder::Lsb, size)?.encode_bounded(raster, limits.bytes)?;
        let blocks = compressed.chunks(255);
        limits.bytes = limits
            .bytes
            .checked_sub(compressed.len() + blocks.len())
            .ok_or(Error::Limit)?;
        self.failed = true;
        self.dst.write_all(&header)?;
        for block in blocks {
            self.dst.write_all(&[block.len() as u8])?;
            self.dst.write_all(block)?;
        }
        self.dst.write_all(&[0])?;
        self.limits = limits;
        self.started = true;
        self.failed = false;
        Ok(())
    }
    pub fn finish(mut self) -> Result<W> {
        if self.failed {
            return Err(Error::Failed);
        }
        if !self.started {
            return Err(Error::Format);
        }
        self.dst.write_all(&[0x3b])?;
        self.dst.flush()?;
        Ok(self.dst)
    }
}
