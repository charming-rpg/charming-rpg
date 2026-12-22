//! Files of pictures and sounds, checked by what they are, not what they are
//! called, and made smaller, before anything is kept (see The file
//! store in docs/server/api-server.md). What a file carries beside what draws or plays
//! it, such as where a photo was taken, is taken out, so it never reaches
//! anyone else; what is kept is read again, so what is served is what was
//! checked.

use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};

use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, Limits};

/// The most a picture can be, as sent.
pub const MAX_PICTURE: usize = 16 * 1024 * 1024;
/// The most a sound can be, as sent.
pub const MAX_SOUND: usize = 32 * 1024 * 1024;
/// The most pixels one can have, whatever its file says it is worth: a small
/// file can claim to be huge, and a tile is worked out from all of it.
pub const MAX_PIXELS: u64 = 40_000_000;
pub const MAX_SIDE: u32 = 16_384;
/// Four bytes for each pixel, and some for the decoder.
const MAX_ALLOC: u64 = MAX_PIXELS * 4 + 64 * 1024 * 1024;
/// A JPEG turned upright is encoded again at this quality.
const JPEG_QUALITY: u8 = 90;

/// What a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Picture,
    Sound,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Picture => "picture",
            Kind::Sound => "sound",
        }
    }
}

/// A file as it is kept: what it turned out to be, and its bytes made
/// smaller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub kind: Kind,
    pub media: &'static str,
    /// The ending of its address, e.g. `png`.
    pub ending: &'static str,
    /// A picture's width and height.
    pub size: Option<(u32, u32)>,
    /// A sound's length, in milliseconds, where its format says it.
    pub length_ms: Option<u64>,
    pub bytes: Vec<u8>,
}

const NOT_KEPT: &str =
    "that is not a picture or a sound Charming keeps: WebP, PNG, JPEG, Ogg, MP3, WAV or FLAC";

/// The type an ending stands for, for a file served by its address.
pub fn media_of(ending: &str) -> Option<&'static str> {
    Some(match ending {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        _ => return None,
    })
}

/// The ending for a type, as `media_of` reads it.
pub fn ending_of(media: &str) -> Option<&'static str> {
    ["png", "jpg", "webp", "ogg", "flac", "wav", "mp3"]
        .into_iter()
        .find(|e| media_of(e) == Some(media))
}

/// Whether these bytes are a picture or a sound this server keeps, and the
/// file it keeps of them.
pub fn check(bytes: &[u8]) -> Result<Checked, String> {
    if is_picture(bytes) {
        return check_picture(bytes);
    }
    if bytes.len() > MAX_SOUND {
        return Err(format!(
            "a sound can be at most {} MB",
            MAX_SOUND / 1024 / 1024
        ));
    }
    if bytes.starts_with(b"OggS") {
        return ogg(bytes);
    }
    if bytes.starts_with(b"fLaC") {
        return flac(bytes);
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE") {
        return wav(bytes);
    }
    if bytes.starts_with(b"ID3") || mp3_frame(bytes) {
        return mp3(bytes);
    }
    Err(NOT_KEPT.to_string())
}

/// Only a picture, refusing a sound.
pub fn check_picture(bytes: &[u8]) -> Result<Checked, String> {
    checked_picture(bytes, true)
}

/// As `check_picture`, but what is kept is only read as far as its header,
/// not decoded whole: for a scenario's own pictures as a world starts, where
/// a picture which cannot be drawn is found when it is first cut, and the GM
/// is told on its map. Decoding each whole took 10 ms for 1024 pixels a side
/// and 35 ms for 2048 (release), on the world's worker as it started.
pub fn check_picture_header(bytes: &[u8]) -> Result<Checked, String> {
    checked_picture(bytes, false)
}

fn checked_picture(bytes: &[u8], whole: bool) -> Result<Checked, String> {
    if bytes.len() > MAX_PICTURE {
        return Err(format!(
            "a picture can be at most {} MB",
            MAX_PICTURE / 1024 / 1024
        ));
    }
    let header = reader(bytes)?;
    let format = header.format();
    let (width, height) = header.into_dimensions().map_err(|e| match e {
        ImageError::Limits(_) => format!("a picture can be at most {MAX_SIDE} pixels a side"),
        _ => damaged(),
    })?;
    if width == 0 || height == 0 {
        return Err("that picture has no pixels".to_string());
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(format!(
            "that picture is {width} by {height}, and a picture can be at most {MAX_PIXELS} pixels"
        ));
    }
    let (media, ending, kept) = match format {
        Some(ImageFormat::Png) => ("image/png", "png", png(bytes)?),
        Some(ImageFormat::Jpeg) => ("image/jpeg", "jpg", jpeg(bytes)?),
        _ => ("image/webp", "webp", webp(bytes)?),
    };
    // What is kept is what was checked
    let size = if whole {
        let picture = decode(&kept)?;
        (picture.width(), picture.height())
    } else {
        reader(&kept)?.into_dimensions().map_err(|_| damaged())?
    };
    Ok(Checked {
        kind: Kind::Picture,
        media,
        ending,
        size: Some(size),
        length_ms: None,
        bytes: kept,
    })
}

fn is_picture(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
}

fn damaged() -> String {
    "that picture is damaged, or cannot be read".to_string()
}

fn sound_damaged(what: &str) -> String {
    format!("that {what} sound is damaged, or cannot be read")
}

fn reader(bytes: &[u8]) -> Result<ImageReader<Cursor<&[u8]>>, String> {
    let unknown = "that is not a WebP, PNG or JPEG picture";
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| unknown.to_string())?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    reader.limits(limits);
    match reader.format() {
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP) => Ok(reader),
        _ => Err(unknown.to_string()),
    }
}

/// Reads a picture in full, with the limits on, never panicking back.
pub fn decode(bytes: &[u8]) -> Result<DynamicImage, String> {
    let read = reader(bytes)?;
    catch_unwind(AssertUnwindSafe(|| read.decode()))
        .map_err(|_| damaged())?
        .map_err(|_| damaged())
}

/// A big-endian `u32` at `at`.
fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn le32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn le16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn le64(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

/// A PNG's chunks which draw it, and no others: the critical ones, and the
/// ancillary ones of colour, transparency and animation. Text, times and
/// Exif go.
fn png(bytes: &[u8]) -> Result<Vec<u8>, String> {
    const DRAWS: [&[u8; 4]; 11] = [
        b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"sBIT", b"pHYs", b"bKGD", b"acTL", b"fcTL",
        b"fdAT",
    ];
    let mut out = bytes[..8].to_vec();
    let mut at = 8;
    while at < bytes.len() {
        let length = be32(bytes, at).ok_or_else(damaged)? as usize;
        let end = at
            .checked_add(12)
            .and_then(|n| n.checked_add(length))
            .filter(|end| *end <= bytes.len())
            .ok_or_else(damaged)?;
        let kind = &bytes[at + 4..at + 8];
        // A chunk's name starts with a capital where nothing can draw it
        // without
        let critical = kind[0].is_ascii_uppercase();
        if critical || DRAWS.iter().any(|d| &d[..] == kind) {
            out.extend_from_slice(&bytes[at..end]);
        }
        at = end;
        if kind == b"IEND" {
            break;
        }
    }
    Ok(out)
}

/// A WebP's chunks which draw it, with its header's flags of Exif and XMP
/// taken off.
fn webp(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut chunks = Vec::new();
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = le32(bytes, at + 4).ok_or_else(damaged)? as usize;
        let end = at
            .checked_add(8)
            .and_then(|n| n.checked_add(size + size % 2))
            .ok_or_else(damaged)?;
        let kind = &bytes[at..at + 4];
        if end > bytes.len() && size % 2 == 1 && at + 8 + size == bytes.len() {
            // A last chunk with its padding left off
            chunks.extend_from_slice(&bytes[at..]);
            chunks.push(0);
            break;
        }
        if end > bytes.len() {
            return Err(damaged());
        }
        if kind != b"EXIF" && kind != b"XMP " {
            let start = chunks.len();
            chunks.extend_from_slice(&bytes[at..end]);
            if kind == b"VP8X" && size >= 1 {
                chunks[start + 8] &= !(0x08 | 0x04);
            }
        }
        at = end;
    }
    let mut out = b"RIFF".to_vec();
    let length = u32::try_from(chunks.len() + 4).map_err(|_| damaged())?;
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(&chunks);
    Ok(out)
}

/// A JPEG's segments which draw it and its colour profile, and no others:
/// Exif, XMP, comments and the rest go. One whose Exif turns it is turned
/// upright and encoded again, as its turn would go with its Exif.
fn jpeg(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let turn = reader(bytes)?
        .into_decoder()
        .ok()
        .and_then(|mut d| d.orientation().ok())
        .unwrap_or(Orientation::NoTransforms);
    if turn != Orientation::NoTransforms {
        let mut picture = decode(bytes)?;
        picture.apply_orientation(turn);
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
            .encode_image(&picture.to_rgb8())
            .map_err(|e| format!("that picture could not be turned upright: {e}"))?;
        return Ok(out);
    }
    let mut out = vec![0xFF, 0xD8];
    let mut at = 2;
    loop {
        // Fill bytes before a marker
        while bytes.get(at) == Some(&0xFF) && bytes.get(at + 1) == Some(&0xFF) {
            at += 1;
        }
        if bytes.get(at) != Some(&0xFF) {
            return Err(damaged());
        }
        let marker = *bytes.get(at + 1).ok_or_else(damaged)?;
        if marker == 0xD9 {
            out.extend_from_slice(&[0xFF, 0xD9]);
            return Ok(out);
        }
        // Markers with no length
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            out.extend_from_slice(&bytes[at..at + 2]);
            at += 2;
            continue;
        }
        let length = usize::from(u16::from_be_bytes([
            *bytes.get(at + 2).ok_or_else(damaged)?,
            *bytes.get(at + 3).ok_or_else(damaged)?,
        ]));
        let end = at + 2 + length;
        if length < 2 || end > bytes.len() {
            return Err(damaged());
        }
        let body = &bytes[at + 4..end];
        let keep = match marker {
            // JFIF, and Adobe's, which says how its colours are written
            0xE0 | 0xEE => true,
            0xE2 => body.starts_with(b"ICC_PROFILE\0"),
            0xE1 | 0xE3..=0xED | 0xEF | 0xFE => false,
            _ => true,
        };
        if keep {
            out.extend_from_slice(&bytes[at..end]);
        }
        at = end;
        if marker == 0xDA {
            // What is scanned runs to the end, as it is
            out.extend_from_slice(&bytes[at..]);
            return Ok(out);
        }
    }
}

/// An Ogg stream of Opus or Vorbis, with its length from its last page. Its
/// comments are kept as written (see The file store in docs/server/api-server.md).
fn ogg(bytes: &[u8]) -> Result<Checked, String> {
    let bad = || sound_damaged("Ogg");
    // The first page: its segments, then the first packet
    let segments = usize::from(*bytes.get(26).ok_or_else(bad)?);
    let packet = bytes.get(27 + segments..).ok_or_else(bad)?;
    let rate = if packet.starts_with(b"OpusHead") {
        // Opus is always 48,000 samples a second, less what it skips
        None
    } else if packet.starts_with(b"\x01vorbis") {
        Some(u64::from(le32(packet, 12).ok_or_else(bad)?))
    } else {
        return Err("that Ogg file holds neither Opus nor Vorbis".to_string());
    };
    let last = bytes
        .windows(4)
        .rposition(|w| w == b"OggS")
        .ok_or_else(bad)?;
    let granule = le64(bytes, last + 6).ok_or_else(bad)?;
    let length_ms = match rate {
        None => {
            let skip = u64::from(le16(packet, 10).ok_or_else(bad)?);
            granule.checked_sub(skip).map(|n| n * 1000 / 48_000)
        }
        Some(0) => None,
        Some(rate) => granule.checked_mul(1000).map(|n| n / rate),
    };
    Ok(Checked {
        kind: Kind::Sound,
        media: "audio/ogg",
        ending: "ogg",
        size: None,
        // A granule of all ones is no length
        length_ms: length_ms.filter(|_| granule != u64::MAX),
        bytes: bytes.to_vec(),
    })
}

/// A FLAC's stream information and seek table, and no other metadata: tags
/// and pictures go.
fn flac(bytes: &[u8]) -> Result<Checked, String> {
    let bad = || sound_damaged("FLAC");
    let mut kept: Vec<&[u8]> = Vec::new();
    let mut at = 4;
    let mut length_ms = None;
    loop {
        let head = *bytes.get(at).ok_or_else(bad)?;
        let size =
            usize::try_from(be32(bytes, at).ok_or_else(bad)? & 0x00FF_FFFF).map_err(|_| bad())?;
        let end = at + 4 + size;
        if end > bytes.len() {
            return Err(bad());
        }
        let kind = head & 0x7F;
        if kind == 0 {
            let info = &bytes[at + 4..end];
            if info.len() < 18 {
                return Err(bad());
            }
            let rate =
                u64::from(info[10]) << 12 | u64::from(info[11]) << 4 | u64::from(info[12] >> 4);
            let samples =
                u64::from(info[13] & 0x0F) << 32 | u64::from(be32(info, 14).ok_or_else(bad)?);
            if rate > 0 && samples > 0 {
                length_ms = Some(samples * 1000 / rate);
            }
        }
        if kind == 0 || kind == 3 {
            kept.push(&bytes[at..end]);
        }
        at = end;
        if head & 0x80 != 0 {
            break;
        }
    }
    if kept.first().is_none_or(|b| b[0] & 0x7F != 0) {
        return Err(bad());
    }
    let mut out = b"fLaC".to_vec();
    let count = kept.len();
    for (i, block) in kept.into_iter().enumerate() {
        let start = out.len();
        out.extend_from_slice(block);
        out[start] = (out[start] & 0x7F) | if i + 1 == count { 0x80 } else { 0 };
    }
    out.extend_from_slice(&bytes[at..]);
    Ok(Checked {
        kind: Kind::Sound,
        media: "audio/flac",
        ending: "flac",
        size: None,
        length_ms,
        bytes: out,
    })
}

/// A WAV's format and data, and nothing else: its list of tags goes.
fn wav(bytes: &[u8]) -> Result<Checked, String> {
    let bad = || sound_damaged("WAV");
    let mut chunks = Vec::new();
    let mut at = 12;
    let mut rate = None;
    let mut data = None;
    while at + 8 <= bytes.len() {
        let kind = &bytes[at..at + 4];
        let size = le32(bytes, at + 4).ok_or_else(bad)? as usize;
        // What is written last may run to the end
        let end = (at + 8).saturating_add(size).min(bytes.len());
        let padded = (end + size % 2).min(bytes.len());
        match kind {
            b"fmt " => {
                rate = le32(bytes, at + 16);
                chunks.extend_from_slice(&bytes[at..padded]);
            }
            b"fact" => chunks.extend_from_slice(&bytes[at..padded]),
            b"data" => {
                if rate.is_none() {
                    return Err(bad());
                }
                data = Some(end - at - 8);
                chunks.extend_from_slice(&bytes[at..padded]);
            }
            _ => {}
        }
        at = padded;
    }
    let (Some(rate), Some(data)) = (rate, data) else {
        return Err(bad());
    };
    let mut out = b"RIFF".to_vec();
    let length = u32::try_from(chunks.len() + 4).map_err(|_| bad())?;
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(&chunks);
    Ok(Checked {
        kind: Kind::Sound,
        media: "audio/wav",
        ending: "wav",
        size: None,
        length_ms: (rate > 0).then(|| data as u64 * 1000 / u64::from(rate)),
        bytes: out,
    })
}

/// Whether an MP3's frame starts here: its sync, a layer, a bit rate and a
/// sample rate which are not the ones left unused.
fn mp3_frame(bytes: &[u8]) -> bool {
    match bytes {
        [0xFF, b, c, ..] => {
            b & 0xE0 == 0xE0 && b & 0x06 != 0 && c >> 4 != 0x0F && (c >> 2) & 0x03 != 0x03
        }
        _ => false,
    }
}

/// An MP3, without its ID3 tags at either end. Its length is not worked out,
/// as an MP3 says it only by counting every frame.
fn mp3(bytes: &[u8]) -> Result<Checked, String> {
    let bad = || sound_damaged("MP3");
    let mut start = 0;
    while bytes.get(start..start + 3) == Some(b"ID3") {
        let flags = *bytes.get(start + 5).ok_or_else(bad)?;
        let size = bytes
            .get(start + 6..start + 10)
            .ok_or_else(bad)?
            .iter()
            .fold(0usize, |n, b| n << 7 | usize::from(b & 0x7F));
        start += 10 + size + if flags & 0x10 != 0 { 10 } else { 0 };
    }
    let mut end = bytes.len();
    if end >= start + 128 && bytes.get(end - 128..end - 125) == Some(b"TAG") {
        end -= 128;
    }
    let frames = bytes.get(start..end).ok_or_else(bad)?;
    if !mp3_frame(frames) {
        return Err(bad());
    }
    Ok(Checked {
        kind: Kind::Sound,
        media: "audio/mpeg",
        ending: "mp3",
        size: None,
        length_ms: None,
        bytes: frames.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_with_text() -> Vec<u8> {
        let picture = image::RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 255]));
        let mut bytes = Vec::new();
        picture
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        // A tEXt chunk after IHDR, which is 8 + 25 bytes in
        let text = b"Author\0Somebody at 51.5N 0.1W";
        let mut chunk = (text.len() as u32).to_be_bytes().to_vec();
        chunk.extend_from_slice(b"tEXt");
        chunk.extend_from_slice(text);
        chunk.extend_from_slice(&[0, 0, 0, 0]);
        bytes.splice(33..33, chunk);
        bytes
    }

    #[test]
    fn a_png_loses_its_text() {
        let bytes = png_with_text();
        let kept = check(&bytes).unwrap();
        assert_eq!(kept.media, "image/png");
        assert_eq!(kept.size, Some((3, 2)));
        assert!(!kept.bytes.windows(4).any(|w| w == b"tEXt"));
        assert_eq!(kept.bytes.len(), bytes.len() - 12 - 29);
    }

    #[test]
    fn a_picture_checked_by_its_header_is_kept_as_one_checked_whole() {
        let bytes = png_with_text();
        let whole = check_picture(&bytes).unwrap();
        let header = check_picture_header(&bytes).unwrap();
        assert_eq!(
            (header.size, header.media, &header.bytes),
            (whole.size, whole.media, &whole.bytes)
        );
    }

    fn jpeg_turned(turn: u8) -> Vec<u8> {
        let picture = image::RgbImage::from_pixel(4, 2, image::Rgb([200, 10, 10]));
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, 90)
            .encode_image(&picture)
            .unwrap();
        // Exif, big-endian, with one entry: its orientation
        let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01".to_vec();
        exif.extend_from_slice(&[0, turn, 0, 0, 0, 0, 0, 0]);
        let mut segment = vec![0xFF, 0xE1];
        segment.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        segment.extend_from_slice(&exif);
        bytes.splice(2..2, segment);
        bytes
    }

    #[test]
    fn a_jpeg_loses_its_exif() {
        let kept = check(&jpeg_turned(1)).unwrap();
        assert_eq!(kept.size, Some((4, 2)));
        assert!(!kept.bytes.windows(4).any(|w| w == b"Exif"));
    }

    #[test]
    fn a_jpeg_turned_by_its_exif_is_turned_upright() {
        let kept = check(&jpeg_turned(6)).unwrap();
        assert_eq!(kept.size, Some((2, 4)), "a quarter turn");
        assert!(!kept.bytes.windows(4).any(|w| w == b"Exif"));
    }

    #[test]
    fn a_webp_loses_its_exif() {
        let picture = image::RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 255]));
        let mut bytes = Vec::new();
        picture
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::WebP)
            .unwrap();
        bytes.extend_from_slice(b"EXIF\x03\0\0\0abc\0");
        let size = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&size.to_le_bytes());
        let kept = check(&bytes).unwrap();
        assert_eq!(kept.media, "image/webp");
        assert!(!kept.bytes.windows(4).any(|w| w == b"EXIF"));
        assert_eq!(le32(&kept.bytes, 4), Some((kept.bytes.len() - 8) as u32));
    }

    fn wav_bytes() -> Vec<u8> {
        let mut chunks = b"fmt \x10\0\0\0\x01\0\x01\0".to_vec();
        chunks.extend_from_slice(&8000u32.to_le_bytes());
        chunks.extend_from_slice(&16000u32.to_le_bytes());
        chunks.extend_from_slice(b"\x02\0\x10\0");
        chunks.extend_from_slice(b"LIST\x04\0\0\0INFO");
        chunks.extend_from_slice(b"data");
        chunks.extend_from_slice(&16000u32.to_le_bytes());
        chunks.extend(std::iter::repeat_n(0u8, 16000));
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&((chunks.len() + 4) as u32).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(&chunks);
        out
    }

    #[test]
    fn a_wav_keeps_its_sound_and_loses_its_tags() {
        let kept = check(&wav_bytes()).unwrap();
        assert_eq!(kept.kind, Kind::Sound);
        assert_eq!(kept.media, "audio/wav");
        assert_eq!(
            kept.length_ms,
            Some(1000),
            "16,000 bytes at 16,000 a second"
        );
        assert!(!kept.bytes.windows(4).any(|w| w == b"LIST"));
    }

    #[test]
    fn a_flac_keeps_its_stream_and_loses_its_tags() {
        let mut bytes = b"fLaC".to_vec();
        // STREAMINFO: 44,100 a second, 88,200 samples
        let mut info = vec![0u8; 18];
        let rate: u64 = 44_100;
        info[10] = (rate >> 12) as u8;
        info[11] = (rate >> 4) as u8;
        info[12] = ((rate & 0x0F) << 4) as u8;
        info[14..18].copy_from_slice(&88_200u32.to_be_bytes());
        bytes.extend_from_slice(&[0x00, 0, 0, 34]);
        bytes.extend_from_slice(&info);
        bytes.extend_from_slice(&[0u8; 16]);
        // VORBIS_COMMENT, the last
        bytes.extend_from_slice(&[0x84, 0, 0, 5]);
        bytes.extend_from_slice(b"ARTST");
        bytes.extend_from_slice(&[0xFF, 0xF8, 1, 2]);
        let kept = check(&bytes).unwrap();
        assert_eq!(kept.length_ms, Some(2000));
        assert!(!kept.bytes.windows(5).any(|w| w == b"ARTST"));
        assert_eq!(
            kept.bytes[4], 0x80,
            "the stream's information is now the last"
        );
        assert!(kept.bytes.ends_with(&[0xFF, 0xF8, 1, 2]));
    }

    fn ogg_page(granule: u64, packet: &[u8]) -> Vec<u8> {
        let mut page = b"OggS\0\x02".to_vec();
        page.extend_from_slice(&granule.to_le_bytes());
        page.extend_from_slice(&[0u8; 12]);
        page.push(1);
        page.push(u8::try_from(packet.len()).unwrap());
        page.extend_from_slice(packet);
        page
    }

    #[test]
    fn an_opus_says_its_length() {
        let mut head = b"OpusHead\x01\x02".to_vec();
        head.extend_from_slice(&312u16.to_le_bytes());
        head.extend_from_slice(&48_000u32.to_le_bytes());
        head.extend_from_slice(&[0, 0, 0]);
        let mut bytes = ogg_page(0, &head);
        bytes.extend(ogg_page(96_000 + 312, b"sound"));
        let kept = check(&bytes).unwrap();
        assert_eq!(kept.media, "audio/ogg");
        assert_eq!(kept.length_ms, Some(2000));
    }

    #[test]
    fn an_mp3_loses_its_tags() {
        let mut bytes = b"ID3\x04\0\0\0\0\0\x05tags!".to_vec();
        bytes.extend_from_slice(&[0xFF, 0xFB, 0x90, 0x64, 1, 2, 3]);
        bytes.extend_from_slice(b"TAG");
        bytes.extend(std::iter::repeat_n(b'x', 125));
        let kept = check(&bytes).unwrap();
        assert_eq!(kept.media, "audio/mpeg");
        assert_eq!(kept.bytes, vec![0xFF, 0xFB, 0x90, 0x64, 1, 2, 3]);
    }

    #[test]
    fn what_is_not_a_picture_or_a_sound_is_refused() {
        assert_eq!(check(b"<svg onload='x'/>").unwrap_err(), NOT_KEPT);
        assert_eq!(check(b"").unwrap_err(), NOT_KEPT);
        let mut png = png_with_text();
        png.truncate(40);
        assert!(check(&png).is_err());
    }

    /// An SVG is not a picture the file store keeps, however it is made: it
    /// is refused whole, so none is rebuilt, filtered or served (see The
    /// file store in docs/server/api-server.md).
    #[test]
    fn an_svg_is_never_kept() {
        let deep = format!(
            "<svg>{}{}</svg>",
            "<g>".repeat(20_000),
            "</g>".repeat(20_000)
        );
        let huge = format!("<svg>{}</svg>", "<rect/>".repeat(2_000_000));
        let drawings: [&[u8]; 9] = [
            b"<svg xmlns='http://www.w3.org/2000/svg'><rect width='1' height='1'/></svg>",
            b"<?xml version='1.0'?><svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>",
            b"<svg xmlns='http://www.w3.org/2000/svg' onload='alert(1)'/>",
            b"<svg xmlns='http://www.w3.org/2000/svg'><image href='https://example.org/x.png'/></svg>",
            b"<svg xmlns='http://www.w3.org/2000/svg'><use href='https://example.org/x.svg#a'/></svg>",
            b"<!DOCTYPE svg [<!ENTITY x 'y'>]><svg xmlns='http://www.w3.org/2000/svg'>&x;</svg>",
            b"<svg xmlns='http://www.w3.org/2000/svg'><foreignObject><iframe src='x'/></foreignObject></svg>",
            deep.as_bytes(),
            huge.as_bytes(),
        ];
        for svg in drawings {
            assert_eq!(check(svg).unwrap_err(), NOT_KEPT);
        }
        // Dressed as a picture it is still not one
        let mut png = png_with_text();
        png.truncate(8);
        png.extend_from_slice(b"<svg onload='x'/>");
        assert!(check(&png).is_err());
    }
}
