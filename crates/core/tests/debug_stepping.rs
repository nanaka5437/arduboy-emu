//! Breakpoint resume and single-stepping semantics.

use arduboy_core::Arduboy;

#[test]
fn run_frame_resumes_past_the_breakpoint_it_stopped_at() {
    let mut a = Arduboy::new(); // all-NOP flash
    a.breakpoints.push(100);
    a.run_frame();
    assert!(a.breakpoint_hit);
    assert_eq!(a.cpu.pc, 100);
    a.breakpoint_hit = false;

    let before = a.cpu.tick;
    a.run_frame();
    assert!(a.cpu.tick > before, "execution must move on");
    // The program wraps at 16K words and stops at the same place again.
    assert!(a.breakpoint_hit);
    assert_eq!(a.cpu.pc, 100);
}

#[test]
fn a_breakpoint_at_the_start_address_is_still_reported() {
    let mut a = Arduboy::new();
    a.breakpoints.push(0);
    a.run_frame();
    assert!(a.breakpoint_hit);
    assert_eq!(a.cpu.tick, 0);
}

#[test]
fn stepping_does_not_run_past_sleep() {
    let mut a = Arduboy::new();
    a.mem.flash[0] = 0x88; // SLEEP
    a.mem.flash[1] = 0x95;
    a.write_data(0x53, 1); // SMCR: SE
    a.step_one();
    assert!(a.cpu.sleeping);
    let (pc, tick) = (a.cpu.pc, a.cpu.tick);
    a.step_one();
    assert_eq!(a.cpu.pc, pc);
    assert!(
        a.cpu.tick > tick,
        "time must pass so interrupts can wake it"
    );
}

#[test]
fn read_watchpoints_cover_peripheral_registers() {
    use arduboy_core::debugger::WatchKind;
    for addr in [0x2F, 0x46, 0x4D, 0x100] {
        // PINF, TCNT0, SPSR, SRAM
        let mut a = Arduboy::new();
        a.debugger.add_watchpoint(addr, WatchKind::Read);
        a.read_data(addr);
        let hit = a.debugger.take_hit().expect("no hit");
        assert_eq!(hit.addr, addr);
        assert_eq!(a.debugger.watchpoints[0].hits, 1);
    }
}
