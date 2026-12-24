//! Loading a HEX replaces the program image as a whole, or not at all.

use arduboy_core::Arduboy;

const LONG: &str = ":0400000001020304F2\n:00000001FF\n";
const SHORT: &str = ":02000000AABB99\n:00000001FF\n";
const BROKEN: &str = ":02000000AABB99\n:02000200AABB00\n";

#[test]
fn input_without_records_keeps_the_running_program() {
    let mut a = Arduboy::new();
    a.load_hex(LONG).unwrap();
    for text in ["\0", "", "not a HEX file\n"] {
        assert!(a.load_hex(text).is_err());
        assert_eq!(a.mem.flash[..4], [1, 2, 3, 4]);
    }
    assert_eq!(a.load_hex(&format!("comment\n{SHORT}")).unwrap(), 2);
    assert_eq!(a.load_hex(":00000001FF\n").unwrap(), 0);
}

#[test]
fn a_shorter_program_leaves_nothing_of_the_old_one() {
    let mut a = Arduboy::new();
    a.load_hex(LONG).unwrap();
    a.load_hex(SHORT).unwrap();
    assert_eq!(a.mem.flash[..4], [0xAA, 0xBB, 0xFF, 0xFF]);
}

#[test]
fn a_broken_file_keeps_the_running_program() {
    let mut a = Arduboy::new();
    a.load_hex(LONG).unwrap();
    assert!(a.load_hex(BROKEN).is_err());
    assert_eq!(a.mem.flash[..4], [1, 2, 3, 4]);
}
