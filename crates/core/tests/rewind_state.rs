//! Rewinding must restore the whole machine, not just the CPU and memory.

use arduboy_core::Arduboy;

/// All-NOP flash with Timer0 (clk/64), Timer1/3 and Timer4 running.
fn running_machine() -> Arduboy {
    let mut a = Arduboy::new();
    a.write_data(0x45, 3); // TCCR0B: clk/64
    a.write_data(0x81, 2); // TCCR1B: clk/8
    a.write_data(0x89, 0x01); // OCR3A = 0x01F3
    a.write_data(0x99, 0x01);
    a.write_data(0x98, 0xF3);
    a.write_data(0x91, 0x0A); // TCCR3B: CTC, clk/8
    a.write_data(0xC1, 4); // TCCR4B: clk/8
    a
}

fn timers(a: &Arduboy) -> [(u64, u16); 4] {
    let (t0, t1) = (a.timer0.save_state(), a.timer1.save_state());
    let (t3, t4) = (a.timer3.save_state(), a.timer4.save_state());
    [
        (t0.tick, t0.tcnt_shadow as u16),
        (t1.tick, t1.tcnt),
        (t3.tick, t3.tcnt),
        (t4.tick, t4.tcnt),
    ]
}

#[test]
fn rewind_restores_timers_and_replays_identically() {
    let mut a = running_machine();
    for _ in 0..3 {
        a.run_frame();
    }
    let snap = a.save_snapshot();
    let at_snapshot = timers(&a);
    for _ in 0..5 {
        a.run_frame();
    }
    let reference = (a.cpu.tick, timers(&a), a.mem.data.clone());

    a.restore_snapshot(&snap);
    assert_eq!(timers(&a), at_snapshot);
    for _ in 0..5 {
        a.run_frame();
    }
    assert_eq!((a.cpu.tick, timers(&a), a.mem.data.clone()), reference);
}

#[test]
fn rewind_restores_display_controller_state() {
    let mut a = Arduboy::new();
    for c in [0xAF, 0x20, 0x01] {
        a.display.receive_command(c); // on, vertical addressing
    }
    a.display.receive_data(0xFF);
    let snap = a.save_snapshot();
    a.display.receive_data(0x81);
    a.display.receive_data(0x18);
    let reference = a.framebuffer_rgba().to_vec();

    // Diverge: horizontal addressing, blanked, different VRAM.
    for c in [0x20, 0x00, 0xAE] {
        a.display.receive_command(c);
    }
    for _ in 0..1024 {
        a.display.receive_data(0x55);
    }

    a.restore_snapshot(&snap);
    a.display.receive_data(0x81);
    a.display.receive_data(0x18);
    assert!(a.framebuffer_rgba() == &reference[..]);
}

#[test]
fn rewind_marks_changed_eeprom_dirty() {
    let mut a = Arduboy::new();
    let snap = a.save_snapshot();
    a.mem.eeprom[5] = 0x42;
    a.eeprom_dirty = false; // the frontend has written 0x42 to disk
    a.restore_snapshot(&snap);
    assert_eq!(a.mem.eeprom[5], 0xFF);
    assert!(a.eeprom_dirty);
}
