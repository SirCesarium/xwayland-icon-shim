use std::fs::{File, create_dir_all};
use std::io::{BufWriter, Error as IoError, ErrorKind};
use std::path::Path;

use png::{BitDepth, ColorType, Encoder};

use crate::errors::Error;
use crate::x11::Icon;

pub fn write(path: &Path, icon: &Icon) -> Result<(), Error> {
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

    let mut rgba = Vec::with_capacity(icon.pixels.len() * 4);

    for pixel in &icon.pixels {
        let [alpha, red, green, blue] = pixel.to_be_bytes();
        rgba.extend_from_slice(&[red, green, blue, alpha]);
    }

    let file = File::create(path).map_err(|source| Error::Write {
        path: path.to_path_buf(),
        source,
    })?;

    let mut encoder = Encoder::new(BufWriter::new(file), icon.width, icon.height);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);

    let mut writer = encoder.write_header().map_err(|source| Error::Encode {
        path: path.to_path_buf(),
        source,
    })?;

    writer
        .write_image_data(&rgba)
        .map_err(|source| Error::Encode {
            path: path.to_path_buf(),
            source,
        })?;

    Ok(())
}
