//! What an MCU reset does (and does not) do to the parts around the MCU.

use arduboy_core::{Arduboy, Button};

#[test]
fn reset_aborts_an_fx_flash_transaction() {
    let mut a = Arduboy::new();
    a.load_fx_data(&[1, 2, 3, 4]);
    for b in [0x03, 0x00] {
        a.fx_flash.transfer(b); // READ, interrupted half-way through its address
    }
    a.reset(); // CS floats high
    a.fx_flash.transfer(0x9F); // JEDEC ID
    assert_eq!(a.fx_flash.transfer(0), 0xEF);
}

#[test]
fn held_buttons_survive_reset() {
    let mut a = Arduboy::new();
    a.set_button(Button::A, true); // PE6, active low
    a.reset();
    assert_eq!(a.read_data(0x2C) & 0x40, 0);
    a.set_button(Button::A, false);
    assert_eq!(a.read_data(0x2C) & 0x40, 0x40);
}
