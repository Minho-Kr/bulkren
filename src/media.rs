//! Photo / media metadata: EXIF capture date and image dimensions.

use chrono::NaiveDateTime;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MediaInfo {
    pub exif_date: Option<NaiveDateTime>,
    pub dims: Option<(usize, usize)>,
}

/// Parse an EXIF ASCII date ("2023:07:14 10:22:33").
pub fn parse_exif_datetime(s: &str) -> Option<NaiveDateTime> {
    let s = s.trim().trim_end_matches('\0');
    NaiveDateTime::parse_from_str(s, "%Y:%m:%d %H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S"))
        .ok()
}

/// Read DateTimeOriginal (falling back to DateTimeDigitized, then DateTime).
pub fn exif_date(path: &Path) -> Option<NaiveDateTime> {
    let file = std::fs::File::open(path).ok()?;
    let mut reader = std::io::BufReader::new(file);
    let ex = exif::Reader::new().read_from_container(&mut reader).ok()?;
    for tag in [
        exif::Tag::DateTimeOriginal,
        exif::Tag::DateTimeDigitized,
        exif::Tag::DateTime,
    ] {
        if let Some(f) = ex.get_field(tag, exif::In::PRIMARY) {
            if let exif::Value::Ascii(ref v) = f.value {
                if let Some(d) = v
                    .first()
                    .and_then(|b| parse_exif_datetime(&String::from_utf8_lossy(b)))
                {
                    return Some(d);
                }
            }
        }
    }
    None
}

pub fn load(path: &Path, want_exif: bool, want_dims: bool) -> MediaInfo {
    MediaInfo {
        exif_date: if want_exif { exif_date(path) } else { None },
        dims: if want_dims {
            imagesize::size(path).ok().map(|s| (s.width, s.height))
        } else {
            None
        },
    }
}
