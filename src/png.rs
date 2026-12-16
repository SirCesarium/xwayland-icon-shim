use std::fs::{create_dir_all, read, write as write_file};
use std::io::Error as IoError;
use std::io::ErrorKind;
use std::path::Path;

use png::{BitDepth, ColorType, Encoder};

use crate::errors::Error;
use crate::x11::Icon;

pub fn write(path: &Path, icon: &Icon) -> Result<(), Error> {
    let bytes = encode(icon, path)?;

    if read(path).is_ok_and(|existing| existing == bytes) {
        return Ok(());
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
    })
}

fn encode(icon: &Icon, path: &Path) -> Result<Vec<u8>, Error> {
    let mut rgba = Vec::with_capacity(icon.pixels.len() * 4);

    for pixel in &icon.pixels {
        let [alpha, red, green, blue] = pixel.to_be_bytes();
        rgba.extend_from_slice(&[red, green, blue, alpha]);
    }

    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, icon.width, icon.height);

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

    writer.finish().map_err(|source| Error::Encode {
        path: path.to_path_buf(),
        source,
    })?;

    Ok(out)
}
