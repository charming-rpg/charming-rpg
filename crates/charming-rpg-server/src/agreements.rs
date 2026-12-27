//! A table's agreements, recorded word for word and signed (see Agreements
//! recorded and signed in MVP62.md): what a statement of agreement says,
//! and checking a signature of one against a user's key.
//!
//! A key is made in the user's browser, ECDSA on P-256 with SHA-256, as
//! WebCrypto makes it, its private half never leaving the browser. The
//! server keeps the public half, as a JSON Web Key, and checks each
//! signature as it is sent: the statement's bytes, as the server gave them
//! to sign, and the signature as WebCrypto gives it, `r` then `s`, 64 bytes,
//! in base64url. A key the server held would say only "the server says so",
//! so it holds none.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::Sec1Point;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Charming's example of a table agreement, which a GM starts from.
pub const EXAMPLE: &str = include_str!("../agreements/table.md");
/// Said wherever agreements are offered.
pub const DISCLAIMER: &str = include_str!("../agreements/disclaimer.md");
/// Said as one signs.
pub const SIGNING: &str = include_str!("../agreements/signing.md");

/// The most characters an agreement's title may have.
pub const MAX_TITLE: usize = 100;
/// The most characters an agreement's text may have.
pub const MAX_TEXT: usize = 20_000;
/// The most characters a key's label may have.
pub const MAX_LABEL: usize = 100;
/// How far a statement's time may be from the server's, either way, in
/// milliseconds: a statement is signed as it is given, so ten minutes is
/// ample, and one kept to be sent later is refused.
pub const LEEWAY_MS: u64 = 10 * 60 * 1000;

/// The public half of a user's key, as WebCrypto exports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicKey {
    pub kty: String,
    pub crv: String,
    pub x: String,
    pub y: String,
}

/// A statement of agreement, as it is signed: who agrees to which text,
/// by its SHA-256, in which world, and when; and, for the GM's
/// countersignature, which signature it countersigns. Its fields are in
/// order, and it is written with no spaces, so it is the same bytes
/// wherever it is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Statement {
    pub agreement: String,
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub countersigns: Option<String>,
    pub sha256: String,
    pub signed_at: u64,
    pub world: String,
}

impl Statement {
    /// The statement's bytes, as they are signed.
    pub fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The statement a text is, if it is one written as `text` writes it,
    /// and nothing else.
    pub fn read(text: &str) -> Option<Statement> {
        let statement: Statement = serde_json::from_str(text).ok()?;
        (statement.text() == text).then_some(statement)
    }
}

/// An agreement's text's SHA-256, as hex.
pub fn sha256(text: &str) -> String {
    crate::secrets::to_hex(&Sha256::digest(text.as_bytes()))
}

/// Why a key or a signature is refused.
pub fn check_key(key: &PublicKey) -> Result<VerifyingKey, String> {
    if key.kty != "EC" || key.crv != "P-256" {
        return Err(
            "a key must be ECDSA on P-256, as a browser makes it: `kty` \"EC\", `crv` \"P-256\""
                .into(),
        );
    }
    let coordinate = |part: &str, what: &str| -> Result<[u8; 32], String> {
        URL_SAFE_NO_PAD
            .decode(part)
            .ok()
            .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
            .ok_or_else(|| format!("a key's `{what}` must be 32 bytes in base64url"))
    };
    let (x, y) = (coordinate(&key.x, "x")?, coordinate(&key.y, "y")?);
    let point = Sec1Point::from_affine_coordinates(&x.into(), &y.into(), false);
    VerifyingKey::from_sec1_point(&point).map_err(|_| "that key is not a point on P-256".into())
}

/// Whether `signature`, in base64url, is `key`'s of `statement`.
pub fn verify(key: &PublicKey, statement: &str, signature: &str) -> Result<(), String> {
    let key = check_key(key)?;
    let bytes = URL_SAFE_NO_PAD
        .decode(signature)
        .map_err(|_| "a signature is in base64url".to_string())?;
    let signature = Signature::from_slice(&bytes)
        .map_err(|_| "a signature is 64 bytes, `r` then `s`, as a browser makes it".to_string())?;
    key.verify(statement.as_bytes(), &signature)
        .map_err(|_| "that signature is not this key's of this statement".to_string())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

    use super::*;
    use p256::ecdsa::SigningKey;
    use p256::ecdsa::signature::Signer;

    fn key_of(signing: &SigningKey) -> PublicKey {
        let point = signing.verifying_key().to_sec1_point(false);
        PublicKey {
            kty: "EC".into(),
            crv: "P-256".into(),
            x: URL_SAFE_NO_PAD.encode(point.x().unwrap()),
            y: URL_SAFE_NO_PAD.encode(point.y().unwrap()),
        }
    }

    fn statement() -> Statement {
        Statement {
            agreement: "a1".into(),
            by: "ann".into(),
            countersigns: None,
            sha256: sha256("We play nicely."),
            signed_at: 1_795_370_000_000,
            world: "crypt".into(),
        }
    }

    #[test]
    fn a_statement_is_the_same_bytes_wherever_it_is_written() {
        let text = statement().text();
        assert_eq!(
            text,
            format!(
                "{{\"agreement\":\"a1\",\"by\":\"ann\",\"sha256\":\"{}\",\"signed_at\":1795370000000,\"world\":\"crypt\"}}",
                sha256("We play nicely.")
            )
        );
        assert_eq!(Statement::read(&text), Some(statement()));
        // Written otherwise, it is not one
        assert_eq!(Statement::read(&text.replace(",\"by\"", ", \"by\"")), None);
        let mut counter = statement();
        counter.countersigns = Some("s1".into());
        assert!(
            counter
                .text()
                .contains("\"countersigns\":\"s1\",\"sha256\"")
        );
    }

    #[test]
    fn a_signature_is_checked_against_its_key_and_statement() {
        let signing = SigningKey::from_slice(&[7; 32]).unwrap();
        let key = key_of(&signing);
        let text = statement().text();
        let signature: Signature = signing.sign(text.as_bytes());
        let sent = URL_SAFE_NO_PAD.encode(signature.to_bytes());
        assert_eq!(verify(&key, &text, &sent), Ok(()));
        // Another statement, another key, or bytes which are no signature
        assert!(verify(&key, &text.replace("ann", "bob"), &sent).is_err());
        let other = key_of(&SigningKey::from_slice(&[9; 32]).unwrap());
        assert!(verify(&other, &text, &sent).is_err());
        assert!(verify(&key, &text, "not base64!").is_err());
        assert!(verify(&key, &text, &URL_SAFE_NO_PAD.encode([1; 10])).is_err());
    }

    /// A browser gives either of a signature's two forms, `s` or its
    /// opposite, about as often, so both are good. A library which took the
    /// low one alone would refuse half of what is signed.
    #[test]
    fn a_signature_is_good_with_either_s() {
        let signing = SigningKey::from_slice(&[7; 32]).unwrap();
        let key = key_of(&signing);
        let text = statement().text();
        let signature: Signature = signing.sign(text.as_bytes());
        let (r, s) = signature.split_scalars();
        let other = Signature::from_scalars(r, -s).unwrap();
        assert_ne!(signature, other);
        for signature in [signature, other] {
            let sent = URL_SAFE_NO_PAD.encode(signature.to_bytes());
            assert_eq!(verify(&key, &text, &sent), Ok(()));
        }
    }

    #[test]
    fn a_key_must_be_p256() {
        let key = key_of(&SigningKey::from_slice(&[7; 32]).unwrap());
        assert!(check_key(&key).is_ok());
        let other_curve = PublicKey {
            crv: "P-384".into(),
            ..key.clone()
        };
        assert!(check_key(&other_curve).is_err());
        let off_the_curve = PublicKey {
            y: key.x.clone(),
            ..key
        };
        assert!(check_key(&off_the_curve).is_err());
    }
}
