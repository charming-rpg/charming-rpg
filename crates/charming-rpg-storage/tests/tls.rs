//! `sslmode` in the users' database's address is honoured (see The users'
//! store in docs/server/users.md): checked against a server which says what it is asked
//! and then declines, so no database is needed.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use charming_rpg_storage::PostgresUsers;

/// The first thing a client sends when it asks for TLS: 8 bytes, the length
/// and the code 80877103.
const SSL_REQUEST: [u8; 8] = [0, 0, 0, 8, 4, 210, 22, 47];

/// Tries to open the store at a server which answers `N` ("no TLS") to a
/// request for it, and closes on anything else. Gives the first eight bytes
/// the client sent, and what opening said.
fn open_at_a_server_without_tls(sslmode: &str) -> ([u8; 8], String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (first, heard) = mpsc::channel();
    std::thread::spawn(move || {
        let mut first = Some(first);
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut head = [0; 8];
            if stream.read_exact(&mut head).is_err() {
                continue;
            }
            if let Some(first) = first.take() {
                first.send(head).unwrap();
            }
            if head == SSL_REQUEST {
                let _ = stream.write_all(b"N");
            }
        }
    });
    let said = PostgresUsers::open(&format!(
        "postgres://charming@127.0.0.1:{port}/charming?sslmode={sslmode}&connect_timeout=1"
    ))
    .err()
    .map(|e| e.0)
    .unwrap_or_default();
    (heard.recv().unwrap(), said)
}

#[test]
fn sslmode_disable_never_asks_for_tls() {
    let (first, _) = open_at_a_server_without_tls("disable");
    assert_ne!(first, SSL_REQUEST);
}

#[test]
fn sslmode_prefer_asks_for_tls_and_goes_on_without_it_if_declined() {
    let (first, said) = open_at_a_server_without_tls("prefer");
    assert_eq!(first, SSL_REQUEST);
    assert!(!said.contains("TLS"), "{said}");
}

#[test]
fn sslmode_require_asks_for_tls_and_fails_if_declined() {
    let (first, said) = open_at_a_server_without_tls("require");
    assert_eq!(first, SSL_REQUEST);
    assert!(said.contains("TLS"), "{said}");
}
