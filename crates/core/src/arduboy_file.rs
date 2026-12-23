//! `.arduboy` file parser.
//!
//! An `.arduboy` file is a ZIP archive containing:
//! - `info.json` — metadata (title, author, description)
//! - `*.hex` — Intel HEX game binary
//! - `*-fx.bin` or `*.bin` — optional FX flash data
//!
//! This module provides a minimal ZIP reader (stored + deflate via miniz_oxide)
//! to extract these files.

use std::collections::HashMap;

/// Parsed contents of an .arduboy file.
#[derive(Debug, Default)]
pub struct ArduboyFile {
    /// Game title from info.json (if present).
    pub title: String,
    /// Author from info.json (if present).
    pub author: String,
    /// Intel HEX data as a string.
    pub hex: Option<String>,
    /// FX flash binary data (game data).
    pub fx_data: Option<Vec<u8>>,
    /// FX flash save data.
    pub fx_save: Option<Vec<u8>>,
    /// All files in the archive: name → data.
    pub files: HashMap<String, Vec<u8>>,
}

/// Parse a .arduboy (ZIP) file from raw bytes.
pub fn parse_arduboy(data: &[u8]) -> Result<ArduboyFile, String> {
    let files = read_zip(data)?;
    let mut result = ArduboyFile::default();
    result.files = files.clone();

    // Sorted names keep every fallback below independent of HashMap order.
    let mut names: Vec<&String> = files.keys().collect();
    names.sort();
    let find = |matches: &dyn Fn(&str) -> bool| -> Option<Vec<u8>> {
        names
            .iter()
            .find(|name| matches(&name.to_lowercase()))
            .map(|name| files[*name].clone())
    };

    // Parse info.json (simple key extraction, no full JSON parser)
    if let Some(info_data) = files.get("info.json").or_else(|| files.get("INFO.JSON")) {
        let info_str = String::from_utf8_lossy(info_data);
        result.title = extract_json_string(&info_str, "title")
            .or_else(|| extract_json_string(&info_str, "name"))
            .unwrap_or_default();
        result.author = extract_json_string(&info_str, "author")
            .or_else(|| extract_json_string(&info_str, "developer"))
            .unwrap_or_default();

        // Take the program and its flash images from the same "binaries" entry:
        // the first one with flash data, or else the first one listed.
        let binary = enclosing_object(&info_str, "flashdata").unwrap_or(&info_str);
        let file_for = |key: &str| {
            extract_json_string(binary, key)
                .and_then(|name| files.get(&name))
                .cloned()
        };
        result.hex = extract_json_string(binary, "filename")
            .filter(|name| name.to_lowercase().ends_with(".hex"))
            .and_then(|name| files.get(&name))
            .map(|content| String::from_utf8_lossy(content).into_owned());
        result.fx_data = file_for("flashdata");
        result.fx_save = file_for("flashsave");
    }

    if result.hex.is_none() {
        result.hex = find(&|n| n.ends_with(".hex"))
            .map(|content| String::from_utf8_lossy(&content).into_owned());
    }
    // FX data: prefer *-fx.bin, then *-data.bin, then any other *.bin
    if result.fx_data.is_none() {
        result.fx_data = find(&|n| n.ends_with("-fx.bin"))
            .or_else(|| find(&|n| n.ends_with("-data.bin")))
            .or_else(|| {
                find(&|n| n.ends_with(".bin") && !n.contains("info") && !n.contains("save"))
            });
    }
    if result.fx_save.is_none() {
        result.fx_save = find(&|n| n.ends_with("-save.bin"));
    }

    if result.hex.is_none() {
        return Err("No .hex file found in .arduboy archive".into());
    }

    Ok(result)
}

/// The innermost `{...}` around the first occurrence of `"key"`, assuming that
/// object holds no nested objects (true for `binaries` entries).
fn enclosing_object<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let at = json.find(&format!("\"{}\"", key))?;
    let start = json[..at].rfind('{')?;
    let end = at + json[at..].find('}')?;
    Some(&json[start..end])
}

/// Simple JSON string value extractor (no full parser).
fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{}\"", key);
    let idx = json.find(&pattern)?;
    let rest = &json[idx + pattern.len()..];
    // Skip whitespace and colon
    let rest = rest.trim_start();
    let rest = rest.strip_prefix(':')?;
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

// ─── Minimal ZIP Reader ─────────────────────────────────────────────────────

fn read_zip(data: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    let mut files = HashMap::new();

    // Find End of Central Directory record (scan backwards)
    let eocd_sig: [u8; 4] = [0x50, 0x4B, 0x05, 0x06];
    let eocd_pos = data
        .windows(4)
        .rposition(|w| w == eocd_sig)
        .ok_or("No End of Central Directory found — not a valid ZIP")?;

    if eocd_pos + 22 > data.len() {
        return Err("EOCD truncated".into());
    }
    let cd_count = u16_le(data, eocd_pos + 10) as usize;
    let cd_offset = u32_le(data, eocd_pos + 16) as usize;

    // Walk Central Directory entries to get reliable sizes + local header offsets
    let mut cd_pos = cd_offset;
    for _ in 0..cd_count {
        if cd_pos.saturating_add(46) > data.len() {
            break;
        }
        let sig = u32_le(data, cd_pos);
        if sig != 0x02014b50 {
            break;
        }

        let method = u16_le(data, cd_pos + 10);
        let comp_size = u32_le(data, cd_pos + 20) as usize;
        let _uncomp_size = u32_le(data, cd_pos + 24) as usize;
        let name_len = u16_le(data, cd_pos + 28) as usize;
        let extra_len_cd = u16_le(data, cd_pos + 30) as usize;
        let comment_len = u16_le(data, cd_pos + 32) as usize;
        let local_offset = u32_le(data, cd_pos + 42) as usize;

        let cd_name_start = cd_pos + 46;
        if cd_name_start + name_len > data.len() {
            break;
        }
        let name =
            String::from_utf8_lossy(&data[cd_name_start..cd_name_start + name_len]).into_owned();

        cd_pos = cd_name_start + name_len + extra_len_cd + comment_len;

        // Skip directories and the resource forks macOS adds ("__MACOSX/._game.hex")
        let base = name.rsplit('/').next().unwrap_or(&name);
        if name.starts_with("__MACOSX/") || base.starts_with("._") {
            continue;
        }
        if name.ends_with('/') || (comp_size == 0 && _uncomp_size == 0) {
            continue;
        }

        // Read data from local file header position
        if local_offset.saturating_add(30) > data.len() {
            continue;
        }
        let local_sig = u32_le(data, local_offset);
        if local_sig != 0x04034b50 {
            continue;
        }
        let local_name_len = u16_le(data, local_offset + 26) as usize;
        let local_extra_len = u16_le(data, local_offset + 28) as usize;
        let data_start = local_offset + 30 + local_name_len + local_extra_len;
        if data_start.saturating_add(comp_size) > data.len() {
            continue;
        }
        let compressed = &data[data_start..data_start + comp_size];

        let file_data = match method {
            0 => compressed.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec(compressed)
                .map_err(|e| format!("Inflate error for {}: {:?}", name, e))?,
            _ => continue,
        };

        // Strip directory prefix for simpler lookup
        let simple_name = base.to_string();
        files.insert(simple_name, file_data.clone());
        if name.contains('/') {
            files.insert(name, file_data);
        }
    }

    if files.is_empty() {
        return Err("No files found in ZIP archive".into());
    }
    Ok(files)
}

fn u16_le(data: &[u8], pos: usize) -> u16 {
    (data[pos] as u16) | ((data[pos + 1] as u16) << 8)
}
fn u32_le(data: &[u8], pos: usize) -> u32 {
    (data[pos] as u32)
        | ((data[pos + 1] as u32) << 8)
        | ((data[pos + 2] as u32) << 16)
        | ((data[pos + 3] as u32) << 24)
}
