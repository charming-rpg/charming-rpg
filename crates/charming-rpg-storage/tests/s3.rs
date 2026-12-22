//! The S3 file store against a real S3-compatible object store, such as
//! MinIO, when `CHARMING_TEST_S3_ENDPOINT` names one, with its bucket made:
//! `CHARMING_TEST_S3_BUCKET`, `CHARMING_TEST_S3_ACCESS_KEY_ID` and
//! `CHARMING_TEST_S3_SECRET_ACCESS_KEY`, and `CHARMING_TEST_S3_REGION` if it
//! is not `us-east-1`. Without one it passes, having tested nothing, as the
//! stand-in in `charming-rpg-server`'s `tests/assets.rs` tests it every time.
#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_storage::files::{FileHash, Files, S3Config, S3Files};

#[test]
fn files_go_into_a_real_object_store_and_come_back() {
    let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let Some(endpoint) = env("CHARMING_TEST_S3_ENDPOINT") else {
        eprintln!("CHARMING_TEST_S3_ENDPOINT is not set, so no object store is tested");
        return;
    };
    let prefix = format!("charming-test-{}", std::process::id());
    let store = S3Files::new(S3Config {
        endpoint,
        region: env("CHARMING_TEST_S3_REGION").unwrap_or_else(|| "us-east-1".into()),
        bucket: env("CHARMING_TEST_S3_BUCKET").unwrap(),
        prefix,
        access_key: env("CHARMING_TEST_S3_ACCESS_KEY_ID").unwrap(),
        secret_key: env("CHARMING_TEST_S3_SECRET_ACCESS_KEY").unwrap(),
    })
    .unwrap();
    let bytes: Vec<u8> = (0..=255u8).cycle().take(70_000).collect();
    let hash = FileHash::of(&bytes);
    assert!(!store.has(&hash).unwrap());
    assert_eq!(store.get(&hash).unwrap(), None);
    store.put(&hash, &bytes).unwrap();
    assert!(store.has(&hash).unwrap());
    assert_eq!(store.get(&hash).unwrap(), Some(bytes));
    assert_eq!(store.list().unwrap(), vec![hash]);
    store.remove(&hash).unwrap();
    store.remove(&hash).unwrap();
    assert!(!store.has(&hash).unwrap());
    assert!(store.list().unwrap().is_empty());
}
