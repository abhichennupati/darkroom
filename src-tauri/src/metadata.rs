use chrono::NaiveDateTime;
use nom_exif::{ExifIter, ExifTag, MediaParser, MediaSource};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Location {
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug)]
pub struct FileMetadata {
    pub date: Option<NaiveDateTime>,
    pub location: Option<Location>,
}

pub fn extract_metadata(path: &Path) -> Result<FileMetadata, String> {
    let mut parser = MediaParser::new();
    let ms = MediaSource::file_path(path).map_err(|e| format!("Failed to open file: {}", e))?;

    if !ms.has_exif() {
        return Ok(FileMetadata { date: None, location: None });
    }

    let iter: ExifIter = parser
        .parse(ms)
        .map_err(|e| format!("Failed to parse metadata: {}", e))?;

    let exif: nom_exif::Exif = iter.into();

    let date = extract_date(&exif);
    let location = extract_location(&exif);

    Ok(FileMetadata { date, location })
}

fn extract_date(exif: &nom_exif::Exif) -> Option<NaiveDateTime> {
    if let Some(value) = exif.get(ExifTag::DateTimeOriginal) {
        return parse_exif_date(&value.to_string());
    }
    if let Some(value) = exif.get(ExifTag::CreateDate) {
        return parse_exif_date(&value.to_string());
    }
    if let Some(value) = exif.get(ExifTag::ModifyDate) {
        return parse_exif_date(&value.to_string());
    }
    None
}

fn parse_exif_date(date_str: &str) -> Option<NaiveDateTime> {
    // Try ISO 8601 format with timezone (e.g., 2026-01-18T13:33:20-08:00)
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(date_str) {
        return Some(dt.naive_local());
    }
    // Try standard EXIF format (e.g., 2026:01:18 13:33:20)
    if let Ok(dt) = NaiveDateTime::parse_from_str(date_str, "%Y:%m:%d %H:%M:%S") {
        return Some(dt);
    }
    None
}

fn extract_location(exif: &nom_exif::Exif) -> Option<Location> {
    let gps = exif.get_gps_info().ok()??;

    let lat = dms_to_decimal(&gps.latitude, gps.latitude_ref);
    let lon = dms_to_decimal(&gps.longitude, gps.longitude_ref);

    Some(Location {
        latitude: lat,
        longitude: lon,
    })
}

fn dms_to_decimal(dms: &nom_exif::LatLng, reference: char) -> f64 {
    let degrees = dms.0.0 as f64 / dms.0.1 as f64;
    let minutes = dms.1.0 as f64 / dms.1.1 as f64;
    let seconds = dms.2.0 as f64 / dms.2.1 as f64;

    let mut decimal = degrees + minutes / 60.0 + seconds / 3600.0;

    if reference == 'S' || reference == 'W' {
        decimal = -decimal;
    }

    decimal
}
