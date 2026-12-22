// Copyright 2026 The gif-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
use super::{DisposalMethod, Error, Frame, Limits, Repeat, Result};
use std::io::Read;
use weezl::{decode, BitOrder, LzwStatus};

struct Input<R> {
    src: R,
    limits: Limits,
}
impl<R: Read> Input<R> {
    fn read(&mut self, buf: &mut [u8]) -> Result<()> {
        self.limits.bytes = self
            .limits
            .bytes
            .checked_sub(buf.len())
            .ok_or(Error::Limit)?;
        self.src.read_exact(buf)?;
        Ok(())
    }
    fn byte(&mut self) -> Result<u8> {
        let mut byte = [0];
        self.read(&mut byte)?;
        Ok(byte[0])
    }
    fn word(&mut self) -> Result<u16> {
        Ok(gif_control::word(self.byte()?, self.byte()?))
    }
    fn table(&mut self, flags: u8) -> Result<Option<Vec<u8>>> {
        let colors = gif_palette::entries(flags);
        if colors == 0 {
            return Ok(None);
        }
        let mut rgb = vec![0; 3 * colors as usize];
        self.read(&mut rgb)?;
        Ok(Some(rgb))
    }
    fn skip_blocks(&mut self) -> Result<()> {
        let mut scratch = [0; 255];
        loop {
            let n = self.byte()? as usize;
            if n == 0 {
                return Ok(());
            }
            self.read(&mut scratch[..n])?;
        }
    }
    fn raster(&mut self, count: usize) -> Result<Vec<u8>> {
        let mut decoder = decode::Decoder::new(BitOrder::Lsb, self.byte()?)?;
        // One extra byte distinguishes a full image awaiting EOI from excess pixels.
        let mut pixels = vec![0; count + 1];
        let mut written = 0;
        let mut block = [0; 255];
        loop {
            let len = self.byte()? as usize;
            if len == 0 {
                break;
            }
            if decoder.has_ended() {
                return Err(Error::Raster);
            }
            self.read(&mut block[..len])?;
            let r = decoder.decode_bytes(&block[..len], &mut pixels[written..]);
            written += r.consumed_out;
            if written > count || r.consumed_in != len || r.status? == LzwStatus::NoProgress {
                return Err(Error::Raster);
            }
        }
        if written != count || !decoder.has_ended() {
            return Err(Error::Raster);
        }
        pixels.pop();
        Ok(pixels)
    }
}

/// Decode one complete GIF, without reading past the trailer.
pub struct Decoder<R> {
    input: Input<R>,
    width: u16,
    height: u16,
    background: Option<u8>,
    global: Option<Vec<u8>>,
    repeat: Option<u16>,
    started: bool,
    done: bool,
    failed: bool,
}

impl<R: Read> Decoder<R> {
    pub fn new(src: R) -> Result<Self> {
        Self::with_limits(src, Limits::default())
    }
    pub fn with_limits(src: R, limits: Limits) -> Result<Self> {
        let mut input = Input { src, limits };
        let mut id = [0; 6];
        input.read(&mut id)?;
        if &id != b"GIF89a" && &id != b"GIF87a" {
            return Err(Error::Format);
        }
        let width = input.word()?;
        let height = input.word()?;
        if width == 0 || height == 0 {
            return Err(Error::Bounds);
        }
        let flags = input.byte()?;
        let bg = input.byte()?;
        let _aspect = input.byte()?;
        let global = input.table(flags)?;
        let background = if global.is_some() {
            if bg as u16 >= gif_palette::entries(flags) {
                return Err(Error::Palette);
            }
            Some(bg)
        } else {
            None
        };
        Ok(Self {
            input,
            width,
            height,
            global,
            background,
            repeat: None,
            started: false,
            done: false,
            failed: false,
        })
    }
    pub fn width(&self) -> u16 {
        self.width
    }
    pub fn height(&self) -> u16 {
        self.height
    }
    pub fn bg_color(&self) -> Option<u8> {
        self.background
    }
    pub fn global_palette(&self) -> Option<&[u8]> {
        self.global.as_deref()
    }
    /// A Netscape loop count is available after reading the first frame.
    pub fn repeat(&self) -> Repeat {
        match self.repeat {
            Some(0) => Repeat::Infinite,
            n => Repeat::Finite(n.unwrap_or(0)),
        }
    }
    pub fn into_inner(self) -> R {
        self.input.src
    }
    pub fn read_next_frame(&mut self) -> Result<Option<Frame>> {
        if self.failed {
            return Err(Error::Failed);
        }
        if self.done {
            return Ok(None);
        }
        self.failed = true;
        let next = self.next()?;
        self.failed = false;
        Ok(next)
    }
    fn next(&mut self) -> Result<Option<Frame>> {
        let mut frame = Frame::default();
        let mut controlled = false;
        let r = &mut self.input;
        loop {
            match r.byte()? {
                0x3b => {
                    if controlled || !self.started {
                        return Err(Error::Format);
                    }
                    self.done = true;
                    return Ok(None);
                }
                0x2c => break,
                0x21 => match r.byte()? {
                    0xf9 => {
                        if controlled || r.byte()? != 4 {
                            return Err(Error::Format);
                        }
                        controlled = true;
                        let (d, user, transparent) =
                            gif_control::parse(r.byte()?).ok_or(Error::Unsupported)?;
                        frame.dispose = match d {
                            0 => DisposalMethod::Any,
                            1 => DisposalMethod::Keep,
                            2 => DisposalMethod::Background,
                            3 => DisposalMethod::Previous,
                            _ => return Err(Error::Unsupported),
                        };
                        frame.needs_user_input = user;
                        frame.delay = r.word()?;
                        frame.transparent = transparent.then_some(r.byte()?);
                        if r.byte()? != 0 {
                            return Err(Error::Format);
                        }
                    }
                    0xfe => r.skip_blocks()?,
                    0xff => {
                        if r.byte()? != 11 {
                            return Err(Error::Format);
                        }
                        let mut name = [0; 11];
                        r.read(&mut name)?;
                        if &name == b"NETSCAPE2.0" {
                            if self.started
                                || self.repeat.is_some()
                                || r.byte()? != 3
                                || r.byte()? != 1
                            {
                                return Err(Error::Format);
                            }
                            self.repeat = Some(r.word()?);
                            if r.byte()? != 0 {
                                return Err(Error::Format);
                            }
                        } else {
                            r.skip_blocks()?;
                        }
                    }
                    _ => return Err(Error::Unsupported),
                },
                _ => return Err(Error::Format),
            }
        }
        frame.left = r.word()?;
        frame.top = r.word()?;
        frame.width = r.word()?;
        frame.height = r.word()?;
        let count = frame.area(self.width, self.height)?;
        r.limits.reserve(count)?;
        let flags = r.byte()?;
        if flags & 0x18 != 0 {
            return Err(Error::Format);
        }
        frame.interlaced = flags & 0x40 != 0;
        frame.palette = r.table(flags)?;
        let active = frame
            .palette
            .as_ref()
            .or(self.global.as_ref())
            .ok_or(Error::Palette)?;
        let colors = (active.len() / 3) as u16;
        frame.buffer = r.raster(count as usize)?;
        frame.validate(colors)?;
        if frame.interlaced {
            frame.buffer = frame.rearrange(false)?;
        }
        self.started = true;
        Ok(Some(frame))
    }
}
