use arduboy_core::{savestate, Arduboy};

#[test]
fn spi_survives_save_and_restore() {
    let mut a = Arduboy::new();
    a.write_data(0x4C, 0x50);
    a.write_data(0x4E, 0x55);
    assert_ne!(a.read_data(0x4D) & 0x80, 0);
    let blob = savestate::save_to_bytes(&a.save_full_state(), 0).unwrap();
    let state = savestate::load_from_bytes(&blob, 0).unwrap();
    let mut b = Arduboy::new();
    b.load_full_state(&state);
    b.read_data(0x4E);
    assert_eq!(b.read_data(0x4D) & 0x80, 0);
}

#[test]
fn restoring_before_status_read_clears_a_stale_latch() {
    let mut a = Arduboy::new();
    a.write_data(0x4E, 0x55);
    let blob = savestate::save_to_bytes(&a.save_full_state(), 0).unwrap();
    a.read_data(0x4D);
    a.load_full_state(&savestate::load_from_bytes(&blob, 0).unwrap());
    a.read_data(0x4E);
    assert_ne!(a.read_data(0x4D) & 0x80, 0);
}

#[test]
fn status_latch_always_occupies_one_byte() {
    let payload = |blob: &[u8]| miniz_oxide::inflate::decompress_to_vec(&blob[9..]).unwrap();
    let mut a = Arduboy::new();
    a.write_data(0x4E, 0x55);
    let clear = savestate::save_to_bytes(&a.save_full_state(), 0).unwrap();
    a.read_data(0x4D);
    let set = savestate::save_to_bytes(&a.save_full_state(), 0).unwrap();
    let (clear_payload, set_payload) = (payload(&clear), payload(&set));
    assert_eq!(clear_payload.len(), set_payload.len());
    assert_eq!(
        (clear_payload.last(), set_payload.last()),
        (Some(&0), Some(&1))
    );

    // Earlier builds left the byte out when the latch was clear.
    let mut old = clear[..9].to_vec();
    let body = &clear_payload[..clear_payload.len() - 1];
    old.extend(miniz_oxide::deflate::compress_to_vec(body, 6));
    let state = savestate::load_from_bytes(&old, 0).unwrap();
    assert!(state.display_ext.is_some());
    assert!(!state.spi.spsr_read);
}
