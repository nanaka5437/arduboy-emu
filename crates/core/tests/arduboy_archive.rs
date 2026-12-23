//! File selection inside `.arduboy` archives.

use arduboy_core::arduboy_file::parse_arduboy;

fn le16(v: usize) -> [u8; 2] {
    (v as u16).to_le_bytes()
}
fn le32(v: usize) -> [u8; 4] {
    (v as u32).to_le_bytes()
}

/// Build a ZIP with stored (uncompressed) entries.
fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    let (mut out, mut dir) = (Vec::new(), Vec::new());
    for (name, body) in files {
        let offset = out.len();
        out.extend(le32(0x04034b50));
        out.extend([0; 14]);
        out.extend(le32(body.len()));
        out.extend(le32(body.len()));
        out.extend(le16(name.len()));
        out.extend(le16(0));
        out.extend(name.bytes());
        out.extend(body.bytes());

        dir.extend(le32(0x02014b50));
        dir.extend([0; 16]);
        dir.extend(le32(body.len()));
        dir.extend(le32(body.len()));
        dir.extend(le16(name.len()));
        dir.extend([0; 12]);
        dir.extend(le32(offset));
        dir.extend(name.bytes());
    }
    let dir_offset = out.len();
    out.extend(&dir);
    out.extend(le32(0x06054b50));
    out.extend([0; 4]);
    out.extend(le16(files.len()));
    out.extend(le16(files.len()));
    out.extend(le32(dir.len()));
    out.extend(le32(dir_offset));
    out.extend(le16(0));
    out
}

// HashMap iteration order is random per map, so repeat each check.
fn always(files: &[(&str, &str)], hex: &str, fx: Option<&str>) {
    let archive = zip(files);
    for _ in 0..32 {
        let f = parse_arduboy(&archive).unwrap();
        assert_eq!(f.hex.as_deref(), Some(hex));
        assert_eq!(f.fx_data.as_deref(), fx.map(str::as_bytes));
    }
}

#[test]
fn macos_resource_forks_are_ignored() {
    always(
        &[
            ("game.hex", "GAME"),
            ("__MACOSX/._game.hex", "JUNK"),
            ("game.bin", "FX"),
            ("__MACOSX/._game.bin", "JUNK"),
        ],
        "GAME",
        Some("FX"),
    );
}

#[test]
fn info_json_selects_the_binary() {
    let info = r#"{"title":"T","binaries":[{"filename":"b.hex"},{"filename":"a.hex"}]}"#;
    always(
        &[("info.json", info), ("a.hex", "A"), ("b.hex", "B")],
        "B",
        None,
    );
}

#[test]
fn hex_and_flash_data_come_from_the_same_binary() {
    let info = r#"{"binaries":[
        {"title":"Plain","filename":"a.hex","device":"Arduboy"},
        {"title":"FX","filename":"fx.hex","flashdata":"fx.bin","device":"ArduboyFX"}]}"#;
    always(
        &[
            ("info.json", info),
            ("a.hex", "A"),
            ("fx.hex", "F"),
            ("fx.bin", "DATA"),
        ],
        "F",
        Some("DATA"),
    );
}

#[test]
fn choice_is_deterministic_without_info_json() {
    always(&[("b.hex", "B"), ("c.hex", "C"), ("a.hex", "A")], "A", None);
}

#[test]
fn malformed_offsets_do_not_panic() {
    let mut archive = zip(&[("game.hex", "GAME")]);
    let eocd = archive.len() - 22;
    archive[eocd + 16..eocd + 20].copy_from_slice(&[0xFF; 4]);
    assert!(parse_arduboy(&archive).is_err());
}
