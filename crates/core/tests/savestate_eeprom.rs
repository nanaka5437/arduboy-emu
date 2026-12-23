//! Loading a state replaces EEPROM, so frontends must be told to persist it.

use arduboy_core::Arduboy;

#[test]
fn loading_different_eeprom_marks_it_dirty() {
    let mut a = Arduboy::new();
    a.mem.eeprom[10] = 1;
    let state = a.save_full_state();
    a.mem.eeprom[10] = 2;
    a.eeprom_dirty = false; // "2" has been written to disk
    a.load_full_state(&state);
    assert_eq!(a.mem.eeprom[10], 1);
    assert!(a.eeprom_dirty);
}

#[test]
fn loading_identical_eeprom_keeps_the_flag() {
    let mut a = Arduboy::new();
    let state = a.save_full_state();
    a.load_full_state(&state);
    assert!(!a.eeprom_dirty);
    // Unsaved changes stay unsaved even if the state holds the same bytes.
    a.eeprom_dirty = true;
    a.load_full_state(&state);
    assert!(a.eeprom_dirty);
}
