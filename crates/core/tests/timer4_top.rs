//! Timer4 counts to OCR4C in every waveform mode (ATmega32u4 datasheet,
//! "Waveform Generation Mode Bit Description"); OCR4C resets to 0xFF.

use arduboy_core::Arduboy;

#[test]
fn normal_mode_wraps_at_ocr4c() {
    let mut a = Arduboy::new();
    a.write_data(0xC1, 1);
    a.timer4.update(300, &mut a.mem.data);
    let s = a.timer4.save_state();
    assert_eq!((s.tcnt, s.tov), (44, 1));
}

#[test]
fn tcnt4_read_is_current_and_latches_the_high_bits() {
    let mut a = Arduboy::new();
    a.write_data(0xBF, 3);
    a.write_data(0xD1, 0xFF); // OCR4C = 0x3FF
    a.write_data(0xBF, 0);
    a.write_data(0xC1, 1);
    a.cpu.tick = 0x234;
    assert_eq!(a.read_data(0xBE), 0x34);
    assert_eq!(a.read_data(0xBF), 0x02);
}
