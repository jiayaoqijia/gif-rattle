// SPDX-License-Identifier: GPL-3.0-only
//! Indexed GIF frames. Each buffer contains one rectangle in display order.
//! Stream I/O and LZW orchestration are tested Rust.
#![forbid(unsafe_code)]

use std::io;
mod reader;
mod writer;
pub use reader::Decoder;
pub use writer::Encoder;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Format,
    Unsupported,
    Bounds,
    Palette,
    Raster,
    Limit,
    Failed,
}
pub type Result<T> = std::result::Result<T, Error>;
impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}
impl From<weezl::LzwError> for Error {
    fn from(err: weezl::LzwError) -> Self {
        match err {
            weezl::LzwError::OutputLimit => Self::Limit,
            _ => Self::Raster,
        }
    }
}

/// Aggregate caps over one GIF stream, including headers and the trailer.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub bytes: usize,
    pub pixels: u64,
    pub frames: u32,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            bytes: 32 << 20,
            pixels: 16 << 20,
            frames: 1024,
        }
    }
}
impl Limits {
    fn reserve(&mut self, pixels: u32) -> Result<()> {
        (self.pixels, self.frames) =
            gif_rect::reserve(self.pixels, self.frames, pixels).ok_or(Error::Limit)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum DisposalMethod {
    #[default]
    Any,
    Keep,
    Background,
    Previous,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    /// Zero omits the application extension.
    Finite(u16),
    Infinite,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub left: u16,
    pub top: u16,
    pub width: u16,
    pub height: u16,
    /// Hundredths of a second.
    pub delay: u16,
    pub dispose: DisposalMethod,
    pub needs_user_input: bool,
    pub transparent: Option<u8>,
    /// The data on the wire uses four passes. The buffer always uses display order.
    pub interlaced: bool,
    /// RGB triples local to this frame. None inherits the global table.
    pub palette: Option<Vec<u8>>,
    pub buffer: Vec<u8>,
}
impl Frame {
    fn area(&self, cols: u16, rows: u16) -> Result<u32> {
        gif_rect::area(cols, rows, self.left, self.top, self.width, self.height)
            .ok_or(Error::Bounds)
    }
    fn validate(&self, colors: u16) -> Result<()> {
        if colors == 0
            || self.transparent.is_some_and(|i| i as u16 >= colors)
            || !gif_palette::check(&self.buffer, colors)
        {
            return Err(Error::Palette);
        }
        Ok(())
    }
    fn rearrange(&self, to_wire: bool) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(self.buffer.len());
        let width = self.width as usize;
        for i in 0..self.height {
            let row = if to_wire {
                gif_rows::display(self.height, i)
            } else {
                gif_rows::rank(self.height, i)
            }
            .ok_or(Error::Bounds)?;
            let start = row as usize * width;
            out.extend_from_slice(&self.buffer[start..start + width]);
        }
        Ok(out)
    }
}
