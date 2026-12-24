use arduboy_core::{savestate, Arduboy};

#[test]
fn adc_survives_save_and_restore() {
    let mut a = Arduboy::new();
    a.write_data(0x7A, 0xA7);
    let blob = savestate::save_to_bytes(&a.save_full_state(), 0).unwrap();
    let state = savestate::load_from_bytes(&blob, 0).unwrap();
    let mut b = Arduboy::new();
    b.load_full_state(&state);
    assert_eq!(b.read_data(0x7A), 0xA7);
}
