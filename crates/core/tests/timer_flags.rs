//! TOVn / OCFnx are single hardware flags: matches that happen while the
//! interrupt is disabled must not queue up.

use arduboy_core::Arduboy;

#[test]
fn timer0_flags_do_not_accumulate() {
    let mut a = Arduboy::new();
    a.write_data(0x45, 1); // clk/1
    a.timer0.update(256 * 50, &mut a.mem.data);
    a.write_data(0x6E, 0x07); // enable COMPA, COMPB, OVF
    let fired = std::iter::from_fn(|| a.timer0.check_interrupt()).count();
    assert_eq!(fired, 3);
}

#[test]
fn timer4_flags_do_not_accumulate() {
    let mut a = Arduboy::new();
    a.write_data(0xC1, 1); // clk/1
    a.timer4.update(1024 * 50, &mut a.mem.data);
    a.write_data(0x72, 0xE4); // enable COMPD, COMPA, COMPB, OVF
    let fired = std::iter::from_fn(|| a.timer4.check_interrupt()).count();
    assert_eq!(fired, 4);
}
