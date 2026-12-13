use arduboy_core::Arduboy;

fn load(words: &[u16]) -> Arduboy {
    let mut a = Arduboy::new();
    for (i, w) in words.iter().enumerate() {
        a.mem.flash[i * 2] = *w as u8;
        a.mem.flash[i * 2 + 1] = (*w >> 8) as u8;
    }
    a
}

/// AVR stores return addresses big-endian on the stack: after CALL the high
/// byte sits at SP+1 and the low byte at SP+2 (avr-libc setjmp/longjmp and
/// GDB backtraces depend on this layout).
#[test]
fn call_pushes_return_address_big_endian() {
    // 0x0000: CALL 0x0100 (return address = word 0x0002)
    let mut a = load(&[0x940E, 0x0100]);
    let sp0 = a.cpu.sp;
    a.step_one();
    assert_eq!(a.cpu.pc, 0x0100);
    assert_eq!(a.cpu.sp, sp0 - 2);
    assert_eq!(a.mem.data[sp0 as usize - 1], 0x00, "high byte at SP+1");
    assert_eq!(a.mem.data[sp0 as usize], 0x02, "low byte at SP+2");
}

#[test]
fn ret_pops_what_call_pushed() {
    // 0x0000: RCALL +1 ; 0x0001: NOP ; 0x0002: RET
    let mut a = load(&[0xD001, 0x0000, 0x9508]);
    let sp0 = a.cpu.sp;
    a.step_one();
    assert_eq!(a.cpu.pc, 0x0002);
    a.step_one();
    assert_eq!(a.cpu.pc, 0x0001);
    assert_eq!(a.cpu.sp, sp0);
}
