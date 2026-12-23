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
