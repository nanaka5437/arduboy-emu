//! Every frontend calls `run_frame` 60 times per second, so 60 frames must
//! emulate one second of CPU time.

use arduboy_core::{Arduboy, CLOCK_HZ};

#[test]
fn sixty_frames_are_one_second() {
    let mut a = Arduboy::new();
    for _ in 0..60 {
        a.run_frame();
    }
    let error = a.cpu.tick.abs_diff(CLOCK_HZ as u64);
    assert!(error < 1000, "off by {error} cycles");
}

#[test]
fn a_frame_yields_one_sixtieth_of_a_second_of_audio() {
    let mut a = Arduboy::new();
    let mut out = Vec::new();
    a.run_frame();
    let pairs = a.audio_buf.render_samples(&mut out, 48_000, CLOCK_HZ, 0.5);
    assert!((799..=801).contains(&pairs), "{pairs} pairs");
}
