//! PNG encoding and writing of extracted window icons.

use std::fs::{create_dir_all, read, write as write_file};
use std::io::Error as IoError;
use std::io::ErrorKind;
use std::path::Path;

use png::{BitDepth, ColorType, Encoder, EncodingError};

use crate::errors::Error;
use crate::x11::Icon;

/// Encodes an ARGB icon as PNG and writes it to `path`, skipping identical files.
///
/// Returns `true` when the file was created or replaced, and `false` when it
/// already contained the same bytes.
///
/// # Errors
///
/// Returns an error when encoding fails or the file cannot be created or written.
pub fn write(path: &Path, icon: &Icon) -> Result<bool, Error> {
    let bytes = encode(icon).map_err(|source| Error::Encode {
        path: path.to_path_buf(),
        source,
    })?;

    if read(path).is_ok_and(|existing| existing == bytes) {
        return Ok(false);
    }

    let Some(parent) = path.parent() else {
        return Err(Error::Write {
            path: path.to_path_buf(),
            source: IoError::from(ErrorKind::InvalidInput),
        });
    };

    create_dir_all(parent).map_err(|source| Error::Write {
        path: parent.to_path_buf(),
        source,
    })?;

    write_file(path, bytes).map_err(|source| Error::Write {
        path: path.to_path_buf(),
        source,
    })?;

    Ok(true)
}

fn encode(icon: &Icon) -> Result<Vec<u8>, EncodingError> {
    let mut rgba = Vec::with_capacity(icon.pixels.len() * 4);

    for pixel in &icon.pixels {
        let [alpha, red, green, blue] = pixel.to_be_bytes();
        rgba.extend_from_slice(&[red, green, blue, alpha]);
    }

    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, icon.width, icon.height);

    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);

    let mut writer = encoder.write_header()?;

    writer.write_image_data(&rgba)?;
    writer.finish()?;

    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::fs::{metadata, read};
    use std::io::Cursor;
    use std::path::Path;

    use png::{BitDepth, ColorType, Decoder};

    use super::{encode, write};
    use crate::errors::Error;
    use crate::test_support::TempDir;
    use crate::x11::Icon;

    fn icon(pixel: u32) -> Icon {
        Icon {
            width: 2,
            height: 1,
            pixels: vec![pixel, pixel],
        }
    }

    fn decode(path: &Path) -> (u32, u32, ColorType, BitDepth, Vec<u8>) {
        let mut reader = Decoder::new(Cursor::new(read(path).unwrap()))
            .read_info()
            .unwrap();

        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut buffer).unwrap();

        (
            frame.width,
            frame.height,
            frame.color_type,
            frame.bit_depth,
            buffer,
        )
    }

    #[test]
    fn encodes_argb_pixels_as_rgba() {
        let dir = TempDir::new();
        let path = dir.path().join("icon.png");

        write(&path, &icon(0x1122_3344)).unwrap();

        assert_eq!(
            read(&path).unwrap()[..8],
            [0x89, b'P', b'N', b'G', 13, 10, 26, 10]
        );

        let (width, height, color, depth, pixels) = decode(&path);

        assert_eq!((width, height), (2, 1));
        assert_eq!((color, depth), (ColorType::Rgba, BitDepth::Eight));
        assert_eq!(pixels, [0x22, 0x33, 0x44, 0x11, 0x22, 0x33, 0x44, 0x11]);
    }

    #[test]
    fn writes_a_single_pixel_icon() {
        let icon = Icon {
            width: 1,
            height: 1,
            pixels: vec![0x0000_0000],
        };

        assert!(encode(&icon).is_ok());
    }

    #[test]
    fn rejects_zero_sized_icons() {
        let dir = TempDir::new();

        let icon = Icon {
            width: 0,
            height: 0,
            pixels: Vec::new(),
        };

        assert!(matches!(
            write(&dir.path().join("empty.png"), &icon),
            Err(Error::Encode { .. })
        ));
    }

    #[test]
    fn leaves_an_identical_icon_untouched() {
        let dir = TempDir::new();
        let path = dir.path().join("icon.png");

        write(&path, &icon(0xff00_0000)).unwrap();

        let before = metadata(&path).unwrap().modified().unwrap();

        assert!(!write(&path, &icon(0xff00_0000)).unwrap());

        assert_eq!(metadata(&path).unwrap().modified().unwrap(), before);
    }

    #[test]
    fn replaces_the_icon_when_the_pixels_change() {
        let dir = TempDir::new();
        let path = dir.path().join("icon.png");

        write(&path, &icon(0xff00_0000)).unwrap();

        let before = metadata(&path).unwrap().modified().unwrap();

        assert!(write(&path, &icon(0xff00_ff00)).unwrap());

        assert_ne!(metadata(&path).unwrap().modified().unwrap(), before);
        assert_eq!(decode(&path).4[..4], [0, 255, 0, 255]);
    }

    #[test]
    fn creates_the_icon_directories() {
        let dir = TempDir::new();
        let path = dir.path().join("a").join("b").join("icon.png");

        write(&path, &icon(0xffff_ffff)).unwrap();

        assert!(path.is_file());
    }
}
