//! TOP source of the 16-bit timer modes that use ICRn or OCRnA.

use arduboy_core::Arduboy;

fn timer1(wgm: u8, icr: u16, ocr_a: u16) -> Arduboy {
    let mut a = Arduboy::new();
    a.write_data(0x87, (icr >> 8) as u8);
    a.write_data(0x86, icr as u8);
    a.write_data(0x89, (ocr_a >> 8) as u8);
    a.write_data(0x88, ocr_a as u8);
    a.write_data(0x80, wgm & 3);
    a.write_data(0x81, ((wgm >> 2) << 3) | 1);
    a
}

#[test]
fn fast_pwm_mode_14_wraps_at_icr() {
    let mut a = timer1(14, 999, 100);
    a.timer1.update(1005, &mut a.mem.data);
    let s = a.timer1.save_state();
    assert_eq!((s.tcnt, s.tov, s.ocf_a), (5, 1, 1));
}

#[test]
fn fast_pwm_mode_15_wraps_at_ocr_a() {
    let mut a = timer1(15, 0, 999);
    a.timer1.update(1005, &mut a.mem.data);
    let s = a.timer1.save_state();
    assert_eq!((s.tcnt, s.tov, s.ocf_a), (5, 1, 1));
}

#[test]
fn ctc_mode_12_clears_at_icr_not_ocr_a() {
    let mut a = timer1(12, 999, 100);
    a.timer1.update(500, &mut a.mem.data);
    assert_eq!(a.timer1.save_state().tcnt, 500);
    a.timer1.update(1005, &mut a.mem.data);
    assert_eq!(a.timer1.save_state().tcnt, 5);
}

#[test]
fn icr_top_survives_a_save_state() {
    let a = timer1(14, 999, 100);
    let mut b = Arduboy::new();
    b.load_full_state(&a.save_full_state());
    b.timer1.update(1005, &mut b.mem.data);
    assert_eq!(b.timer1.save_state().tcnt, 5);
}
