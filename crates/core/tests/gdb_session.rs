//! GDB remote protocol behaviour over a real local socket.

use arduboy_core::gdb_server::{GdbAction, GdbServer, GdbSession};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

fn connect() -> (GdbSession, TcpStream) {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let server = GdbServer::bind(port).unwrap();
    let client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    (server.accept().unwrap(), client)
}

fn process(s: &mut GdbSession) -> GdbAction {
    let regs = std::array::from_fn(|i| i as u8);
    s.process_packet(&regs, 0x80, 0x0AFF, 0x10, &[0; 64], &mut [0; 256])
        .unwrap()
}

/// Send one packet (pre-acknowledging the reply); returns the action and reply.
fn exchange(s: &mut GdbSession, c: &mut TcpStream, packet: &str) -> (GdbAction, String) {
    c.write_all(format!("${packet}#00+").as_bytes()).unwrap();
    let action = process(s);
    let mut reply = Vec::new();
    let mut byte = [0u8; 1];
    while byte[0] != b'#' {
        c.read_exact(&mut byte).unwrap();
        reply.push(byte[0]);
    }
    c.read_exact(&mut [0u8; 2]).unwrap();
    let reply = String::from_utf8(reply).unwrap();
    let start = reply.find('$').unwrap() + 1;
    (action, reply[start..reply.len() - 1].to_string())
}

#[test]
fn single_register_writes_are_applied() {
    let (mut s, mut c) = connect();
    let (action, reply) = exchange(&mut s, &mut c, "P5=ab");
    assert_eq!(reply, "OK");
    let GdbAction::SetRegisters(r) = action else {
        panic!("{action:?}")
    };
    assert_eq!((r.regs[5], r.regs[6]), (0xAB, 6));
    assert_eq!((r.sreg, r.sp, r.pc), (0x80, 0x0AFF, 0x10));

    let (action, _) = exchange(&mut s, &mut c, "P22=34120000"); // PC, byte address
    let GdbAction::SetRegisters(r) = action else {
        panic!("{action:?}")
    };
    assert_eq!(r.pc, 0x1234 / 2);
}

#[test]
fn all_register_write_round_trips() {
    let (mut s, mut c) = connect();
    let image = format!("{}01fe0a40000000", "7f".repeat(32));
    let (action, reply) = exchange(&mut s, &mut c, &format!("G{image}"));
    assert_eq!(reply, "OK");
    let GdbAction::SetRegisters(r) = action else {
        panic!("{action:?}")
    };
    assert_eq!(r.regs, [0x7F; 32]);
    assert_eq!((r.sreg, r.sp, r.pc), (1, 0x0AFE, 0x20));
}

#[test]
fn malformed_register_writes_are_rejected() {
    let (mut s, mut c) = connect();
    for packet in ["G00", "P99=00", "P5=", "P5"] {
        let (action, reply) = exchange(&mut s, &mut c, packet);
        assert!(matches!(action, GdbAction::None), "{packet}");
        assert_eq!(reply, "E01", "{packet}");
    }
}

#[test]
fn unimplemented_watchpoints_are_reported_as_unsupported() {
    let (mut s, mut c) = connect();
    for packet in ["Z2,800100,1", "Z3,800100,1", "z4,800100,1"] {
        assert_eq!(exchange(&mut s, &mut c, packet).1, "", "{packet}");
    }
}

#[test]
fn oversized_memory_reads_are_limited() {
    let (mut s, mut c) = connect();
    let (_, reply) = exchange(&mut s, &mut c, "m0,ffffffff");
    assert!(!reply.is_empty() && reply.len() <= 0x4000);
}

#[test]
fn interrupt_is_an_action_without_a_reply_of_its_own() {
    let (mut s, mut c) = connect();
    c.write_all(&[0x03]).unwrap();
    assert!(matches!(process(&mut s), GdbAction::Interrupt));
    c.set_nonblocking(true).unwrap();
    assert!(c.read(&mut [0u8; 8]).is_err(), "nothing may be sent yet");
}

#[test]
fn a_closed_connection_is_noticed_while_running() {
    let (mut s, c) = connect();
    drop(c);
    std::thread::sleep(std::time::Duration::from_millis(100));
    s.set_nonblocking(true).unwrap();
    assert!(s.has_pending());
    s.set_nonblocking(false).unwrap();
    assert!(matches!(process(&mut s), GdbAction::Disconnect));
}
