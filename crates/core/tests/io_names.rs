//! Debugger register names must match the data-space addresses in the
//! ATmega32u4 / ATmega328P register summaries.

use arduboy_core::debugger::io_name;

#[test]
fn atmega32u4_names() {
    for (addr, name) in [
        (0x38, "TIFR3"),
        (0x39, "TIFR4"),
        (0x54, "MCUSR"),
        (0x55, "MCUCR"),
        (0x71, "TIMSK3"),
        (0x72, "TIMSK4"),
        (0xBE, "TCNT4"),
        (0xBF, "TC4H"),
        (0xC0, "TCCR4A"),
        (0xC4, "TCCR4E"),
        (0xD1, "OCR4C"),
    ] {
        assert_eq!(io_name(addr, false), Some(name), "0x{addr:02X}");
    }
}

#[test]
fn atmega328p_names() {
    for (addr, name) in [(0x54, "MCUSR"), (0x55, "MCUCR"), (0x37, "TIFR2")] {
        assert_eq!(io_name(addr, true), Some(name), "0x{addr:02X}");
    }
}
