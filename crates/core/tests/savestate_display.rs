//! Save states must carry the SSD1306 addressing mode, GDDRAM and blanking.

use arduboy_core::{savestate, Arduboy};

fn round_trip(a: &Arduboy) -> Arduboy {
    let blob = savestate::save_to_bytes(&a.save_full_state(), a.cpu_type_byte()).unwrap();
    let mut b = Arduboy::new();
    let state = savestate::load_from_bytes(&blob, b.cpu_type_byte()).unwrap();
    b.load_full_state(&state);
    b
}

#[test]
fn vertical_addressing_survives_a_round_trip() {
    let mut a = Arduboy::new();
    for c in [0xAF, 0x20, 0x01] {
        a.display.receive_command(c);
    }
    a.display.receive_data(0xFF);
    let mut b = round_trip(&a);
    for d in [0x81, 0x18] {
        a.display.receive_data(d);
        b.display.receive_data(d);
    }
    assert!(a.framebuffer_rgba() == b.framebuffer_rgba());
}

#[test]
fn image_survives_saving_while_the_display_is_off() {
    let mut a = Arduboy::new();
    a.display.receive_command(0xAF);
    a.display.receive_data(0xFF);
    let lit = a.framebuffer_rgba().to_vec();
    a.display.receive_command(0xAE);
    let mut b = round_trip(&a);
    b.display.receive_data(0xFF);
    assert_eq!(b.framebuffer_rgba()[4], 0, "display must still be off");
    b.display.receive_command(0xAF);
    assert_eq!(b.framebuffer_rgba()[0], lit[0], "GDDRAM must be kept");
}

#[test]
fn states_from_older_versions_still_load() {
    let mut a = Arduboy::new();
    a.display.receive_command(0xAF);
    a.display.receive_data(0xFF);
    let mut state = a.save_full_state();
    state.display_ext = None; // what version 0.9.0 wrote
    let blob = savestate::save_to_bytes(&state, 0).unwrap();
    let state = savestate::load_from_bytes(&blob, 0).unwrap();
    assert!(state.display_ext.is_none());
    let mut b = Arduboy::new();
    b.load_full_state(&state);
    assert!(a.framebuffer_rgba() == b.framebuffer_rgba());
}
