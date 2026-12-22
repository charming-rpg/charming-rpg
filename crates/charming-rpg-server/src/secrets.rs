//! What the server keeps secret from its own files: the key which seals each
//! Discord webhook's token (see Discord in docs/server/api-server.md), and writing a secret
//! so that nobody else on the computer reads it.
//!
//! The key is `secrets.key`, beside the worlds, and is never backed up, so a
//! backup of the worlds holds no token which opens (see Backing up in
//! docs/server/stack.md). The randomness here is the operating system's, not any
//! world's generator: it changes no game result and is never recorded.

use std::path::Path;

use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};

/// The key's file, by name: a backup never copies it.
pub const KEY_FILE: &str = "secrets.key";

const KEY_BYTES: usize = 32;

/// The key which seals a secret kept in a world's files: ChaCha20-Poly1305,
/// with a new random nonce for each sealing, and the world's id as
/// associated data, so a file moved to another world does not open.
pub struct SecretKey(LessSafeKey);

impl std::fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SecretKey(<key>)")
    }
}

impl SecretKey {
    /// The key kept at `path`, made at random the first time.
    pub fn kept(path: &Path) -> Result<SecretKey, String> {
        let bytes = match std::fs::read_to_string(path) {
            Ok(text) => from_hex(text.trim())
                .filter(|b| b.len() == KEY_BYTES)
                .ok_or_else(|| {
                    format!(
                        "{} is not a key: remove it, and a new one is made, after which each Discord channel is linked again",
                        path.display()
                    )
                })?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let mut bytes = vec![0u8; KEY_BYTES];
                getrandom::fill(&mut bytes)
                    .map_err(|e| format!("no key could be made for secrets: {e}"))?;
                write_private(path, &to_hex(&bytes))
                    .map_err(|e| format!("{} could not be written: {e}", path.display()))?;
                bytes
            }
            Err(e) => return Err(format!("{} could not be read: {e}", path.display())),
        };
        SecretKey::from_bytes(&bytes)
    }

    /// A key of 32 bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<SecretKey, String> {
        let key = UnboundKey::new(&CHACHA20_POLY1305, bytes)
            .map_err(|_| "a secrets key is 32 bytes".to_string())?;
        Ok(SecretKey(LessSafeKey::new(key)))
    }

    /// `secret` sealed for world `world`: the nonce and the sealed bytes, as
    /// hexadecimal text.
    pub fn seal(&self, world: &str, secret: &str) -> Result<String, String> {
        let mut nonce = [0u8; NONCE_LEN];
        getrandom::fill(&mut nonce).map_err(|e| format!("no nonce could be made: {e}"))?;
        let mut sealed = secret.as_bytes().to_vec();
        self.0
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(world.as_bytes()),
                &mut sealed,
            )
            .map_err(|_| "a secret could not be sealed".to_string())?;
        let mut all = nonce.to_vec();
        all.extend(sealed);
        Ok(to_hex(&all))
    }

    /// What `sealed` holds, if this key sealed it for world `world`.
    pub fn open(&self, world: &str, sealed: &str) -> Option<String> {
        let all = from_hex(sealed)?;
        if all.len() < NONCE_LEN {
            return None;
        }
        let (nonce, rest) = all.split_at(NONCE_LEN);
        let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
        let mut bytes = rest.to_vec();
        let plain = self
            .0
            .open_in_place(nonce, Aad::from(world.as_bytes()), &mut bytes)
            .ok()?;
        String::from_utf8(plain.to_vec()).ok()
    }
}

/// Bytes as lower-case hex, two digits each.
pub(crate) fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

/// Writes `text` to `path` for its owner alone (mode 0600): whole to a file
/// beside it, which is then moved into place, so it is never half written and
/// never readable by others, not even for a moment.
pub fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    let mut name = path.as_os_str().to_owned();
    name.push(".new");
    let partial = std::path::PathBuf::from(name);
    // One left by a crash may have a wider mode, which opening it would keep
    let _ = std::fs::remove_file(&partial);
    create_private(&partial, text)
        .and_then(|()| std::fs::rename(&partial, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&partial);
        })
}

/// Writes a new file for its owner alone (mode 0600), and fails if there is
/// one.
#[cfg(unix)]
pub(crate) fn create_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(text.as_bytes())
}

#[cfg(not(unix))]
pub(crate) fn create_private(path: &Path, text: &str) -> std::io::Result<()> {
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_two_lower_case_hex_digits_each() {
        assert_eq!(to_hex(&[0, 7, 0xab, 0xff]), "0007abff");
        assert_eq!(to_hex(&[]), "");
    }

    #[test]
    fn a_secret_opens_only_with_its_key_and_its_world() {
        let key = SecretKey::from_bytes(&[7; 32]).unwrap();
        let sealed = key.seal("w", "Secret-token").unwrap();
        assert!(!sealed.contains("Secret"));
        assert_eq!(key.open("w", &sealed).as_deref(), Some("Secret-token"));
        assert_eq!(key.open("other", &sealed), None);
        let another = SecretKey::from_bytes(&[8; 32]).unwrap();
        assert_eq!(another.open("w", &sealed), None);
        // A new nonce each time
        assert_ne!(sealed, key.seal("w", "Secret-token").unwrap());
        for bad in ["", "zz", "00", &sealed[..sealed.len() - 2]] {
            assert_eq!(key.open("w", bad), None, "{bad}");
        }
    }
}
