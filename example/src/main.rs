// Copyright 2026 The gif-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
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
    let second = Frame {
        left: 1,
        top: 2,
        width: 2,
        height: 1,
        delay: 10,
        transparent: Some(0),
        palette: Some(vec![0, 0, 0, 20, 30, 40]),
        buffer: vec![0, 1],
        ..Frame::default()
    };
    writer.write_frame(&first)?;
    writer.write_frame(&second)?;
    let bytes = writer.finish()?;
    let mut reader = Decoder::new(bytes.as_slice())?;
    assert_eq!(reader.read_next_frame()?, Some(first));
    assert_eq!(reader.repeat(), Repeat::Infinite);
    assert_eq!(reader.read_next_frame()?, Some(second));
    assert!(reader.read_next_frame()?.is_none());
    println!("2 indexed frames on a 4 x 5 screen, {} bytes", bytes.len());
    Ok(())
}
