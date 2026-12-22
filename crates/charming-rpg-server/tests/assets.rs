//! Pictures and sounds (see Assets in a world in docs/server/api-server.md): files kept once in the file store,
//! in a folder or an S3-compatible object store, and served by addresses the
//! server signed, from an origin of their own where there is one.
#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::response::IntoResponse;
use http_body_util::BodyExt;
use image::{ImageFormat, Rgba, RgbaImage};
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::storage::Clock;
use charming_rpg_server::{Config, FilesConfig, Worlds, router};
use charming_rpg_storage::files::{FileHash, Files, S3Config, S3Files};
use std::sync::atomic::{AtomicU64, Ordering};

mod support;

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "0.1.0"
}

entity_type "being" {
}

entity_type "hidden" {
  visible = false
}
"#;

const SCENARIO: &str = r#"
scenario "hall" {
  name               = "Hall"
  version            = "0.1.0"
  system             = s
  min_system_version = "0.1.0"
  players            = [red, blue]
  gm                 = "manual"
}

entity "red" {
  type = being
  name = "Red"
}

entity "blue" {
  type = being
  name = "Blue"
}

entity "lurker" {
  type = hidden
  name = "The lurker"
}
"#;

/// A photo, as a camera writes one: a JPEG with Exif saying where it was.
fn photo() -> Vec<u8> {
    let picture = image::RgbImage::from_pixel(8, 4, image::Rgb([20, 120, 40]));
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90)
        .encode_image(&picture)
        .unwrap();
    let exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\0GPS 51.5N 0.1W";
    let mut segment = vec![0xFF, 0xE1];
    segment.extend_from_slice(&u16::try_from(exif.len() + 2).unwrap().to_be_bytes());
    segment.extend_from_slice(exif);
    bytes.splice(2..2, segment);
    bytes
}

fn png() -> Vec<u8> {
    let picture = RgbaImage::from_pixel(4, 4, Rgba([200, 0, 0, 255]));
    let mut bytes = Vec::new();
    picture
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

/// A second of silence, as a WAV.
fn wav() -> Vec<u8> {
    let mut chunks = b"fmt \x10\0\0\0\x01\0\x01\0".to_vec();
    chunks.extend_from_slice(&8000u32.to_le_bytes());
    chunks.extend_from_slice(&16000u32.to_le_bytes());
    chunks.extend_from_slice(b"\x02\0\x10\0data");
    chunks.extend_from_slice(&16000u32.to_le_bytes());
    chunks.extend(std::iter::repeat_n(0u8, 16000));
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&u32::try_from(chunks.len() + 4).unwrap().to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(&chunks);
    out
}

struct Server {
    router: Router,
    worlds: Arc<Worlds>,
    dir: tempfile::TempDir,
    gm: String,
    player: String,
    now: Arc<AtomicU64>,
}

/// The server's clock, which a test moves on.
struct AtClock(Arc<AtomicU64>);

impl Clock for AtClock {
    fn now(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

async fn server(files: FilesConfig) -> Server {
    // 2025-11-24, at noon
    let now = Arc::new(AtomicU64::new(1_764_000_000_000));
    let dir = tempfile::tempdir().unwrap();
    let content = dir.path().join("content");
    std::fs::create_dir_all(content.join("systems/s")).unwrap();
    std::fs::create_dir_all(content.join("scenarios/hall")).unwrap();
    std::fs::write(content.join("systems/s/system.charmrpg"), SYSTEM).unwrap();
    std::fs::write(content.join("scenarios/hall/scenario.charmrpg"), SCENARIO).unwrap();
    let worlds = Arc::new(
        Worlds::new(Config {
            content,
            worlds: dir.path().join("worlds"),
            idle: None,
            clock: {
                let now = Arc::clone(&now);
                Arc::new(move || Box::new(AtClock(Arc::clone(&now))))
            },
            server_token: None,
            oidc: None,
            tls: None,
            discord: charming_rpg_server::DiscordPosting::Off,
            files,
            limits: Default::default(),
        })
        .unwrap(),
    );
    let mut server = Server {
        router: router(Arc::clone(&worlds)),
        worlds,
        dir,
        gm: String::new(),
        player: String::new(),
        now,
    };
    let body = json!({ "id": "w", "system": "s", "scenario": "hall", "seed": 1 });
    let (status, _, bytes) = server
        .send(
            "",
            "POST",
            "/api/v1/worlds",
            Some(body.to_string().into_bytes()),
            &[("content-type", "application/json")],
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let made: Value = serde_json::from_slice(&bytes).unwrap();
    server.gm = made["tokens"]["gm"].as_str().unwrap().to_string();
    server.player = made["tokens"]["player"].as_str().unwrap().to_string();
    server
}

impl Server {
    async fn send(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        headers: &[(&str, &str)],
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut request = Request::builder().method(method).uri(path);
        if !token.is_empty() {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = self
            .router
            .clone()
            .oneshot(
                request
                    .body(body.map_or_else(Body::empty, Body::from))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, headers, bytes.to_vec())
    }

    /// Uploads a file to the world, and gives what the world lists of it.
    async fn upload(&self, bytes: Vec<u8>, label: &str) -> Value {
        let (status, _, said) = self
            .send(
                &self.gm,
                "POST",
                &format!("/api/v1/worlds/w/assets?label={label}"),
                Some(bytes),
                &[],
            )
            .await;
        assert_eq!(
            status,
            StatusCode::CREATED,
            "{}",
            String::from_utf8_lossy(&said)
        );
        let id = serde_json::from_slice::<Value>(&said).unwrap()["id"].clone();
        let (_, _, listed) = self
            .send(&self.gm, "GET", "/api/v1/worlds/w/assets", None, &[])
            .await;
        let listed: Value = serde_json::from_slice(&listed).unwrap();
        listed["assets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == id)
            .unwrap()
            .clone()
    }
}

/// A signed address as the page asks for it: relative to its `<base>`.
fn path_of(url: &str) -> String {
    format!("/{url}")
}

#[tokio::test]
async fn a_photo_is_kept_once_without_its_exif_and_served_by_its_address() {
    let server = server(FilesConfig::default()).await;
    let asset = server.upload(photo(), "Fen").await;
    assert_eq!(asset["kind"], "picture");
    assert_eq!(asset["media"], "image/jpeg");
    assert_eq!(asset["label"], "Fen");
    assert_eq!(
        (asset["width"].clone(), asset["height"].clone()),
        (json!(8), json!(4))
    );
    let url = asset["url"].as_str().unwrap();
    assert!(url.starts_with("files/"), "{url}");

    // Served with no token, as an <img> sends none
    let (status, headers, bytes) = server.send("", "GET", &path_of(url), None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "image/jpeg");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert!(
        headers["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("sandbox")
    );
    assert!(
        !bytes.windows(4).any(|w| w == b"GPS "),
        "where it was taken is gone"
    );

    // In the file store, by its hash, and not in the world's file
    let hash = asset["hash"].as_str().unwrap();
    let kept = server
        .dir
        .path()
        .join("worlds/files")
        .join(&hash[..2])
        .join(hash);
    assert_eq!(std::fs::read(kept).unwrap(), bytes);
    let world = std::fs::read(server.dir.path().join("worlds/w.db")).unwrap();
    assert!(
        !world
            .windows(bytes.len().min(64))
            .any(|w| w == &bytes[..bytes.len().min(64)])
    );

    // The same file again is one file
    let again = server.upload(photo(), "Fen%20again").await;
    assert_eq!(again["hash"], asset["hash"]);
    assert_ne!(again["id"], asset["id"]);
}

#[tokio::test]
async fn an_address_changed_or_ended_is_not_there() {
    let server = server(FilesConfig::default()).await;
    let url = server.upload(png(), "Map").await["url"]
        .as_str()
        .unwrap()
        .to_string();
    let changed = url.replace("sign=", "sign=0");
    let other = url.replacen("files/", "files/0", 1);
    let longer = {
        let until: u64 = url
            .split("until=")
            .nth(1)
            .unwrap()
            .split('&')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        url.replace(
            &format!("until={until}"),
            &format!("until={}", until + 3600),
        )
    };
    for bad in [changed, other, longer, "files/nothing.png".to_string()] {
        let (status, _, _) = server.send("", "GET", &path_of(&bad), None, &[]).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{bad}");
    }
}

#[tokio::test]
async fn a_sound_is_served_in_part_as_a_browser_asks() {
    let server = server(FilesConfig::default()).await;
    let asset = server.upload(wav(), "Silence").await;
    assert_eq!(asset["kind"], "sound");
    assert_eq!(asset["length_ms"], 1000);
    let url = path_of(asset["url"].as_str().unwrap());
    let (status, headers, bytes) = server
        .send("", "GET", &url, None, &[("range", "bytes=0-9")])
        .await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(bytes, b"RIFF\xa4\x3e\0\0WA".to_vec());
    assert!(
        headers["content-range"]
            .to_str()
            .unwrap()
            .starts_with("bytes 0-9/")
    );
    assert_eq!(headers["accept-ranges"], "bytes");
}

#[tokio::test]
async fn files_of_their_own_origin_are_served_only_there() {
    let server = server(FilesConfig {
        origin: Some("https://files.example.org".into()),
        ..FilesConfig::default()
    })
    .await;
    let url = server.upload(png(), "Map").await["url"]
        .as_str()
        .unwrap()
        .to_string();
    let path = url
        .strip_prefix("https://files.example.org")
        .unwrap()
        .to_string();
    assert!(path.starts_with("/files/"), "{url}");
    let (status, _, _) = server
        .send("", "GET", &path, None, &[("host", "charming.example.org")])
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "not from the page's origin");
    let (status, _, _) = server
        .send("", "GET", &path, None, &[("host", "files.example.org")])
        .await;
    assert_eq!(status, StatusCode::OK);
    // The page lets pictures and sounds come from there
    let (_, headers, _) = server.send("", "GET", "/", None, &[]).await;
    let policy = headers["content-security-policy"].to_str().unwrap();
    assert!(
        policy.contains("img-src 'self' data: https://files.example.org;"),
        "{policy}"
    );
    assert!(
        policy.contains("media-src 'self' https://files.example.org;"),
        "{policy}"
    );
}

/// An S3-compatible object store, which keeps what it is sent and refuses
/// any request whose signature is not the one its keys make.
struct StandIn {
    address: String,
    objects: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    refused: Arc<Mutex<u32>>,
}

fn s3(address: &str) -> S3Config {
    S3Config {
        endpoint: format!("http://{address}"),
        region: "eu-west-2".into(),
        bucket: "tables".into(),
        prefix: "charming".into(),
        access_key: "AKIDEXAMPLE".into(),
        secret_key: "a secret".into(),
    }
}

async fn stand_in() -> StandIn {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let objects: Arc<Mutex<BTreeMap<String, Vec<u8>>>> = Arc::default();
    let refused: Arc<Mutex<u32>> = Arc::default();
    let (kept, no, config) = (Arc::clone(&objects), Arc::clone(&refused), s3(&address));
    let app = Router::new().fallback(move |request: axum::extract::Request| {
        let (kept, no, config) = (Arc::clone(&kept), Arc::clone(&no), config.clone());
        async move {
            let (parts, body) = request.into_parts();
            let body = body.collect().await.unwrap().to_bytes().to_vec();
            let query: Vec<(String, String)> = parts
                .uri
                .query()
                .map(|q| {
                    form_urlencoded::parse(q.as_bytes())
                        .map(|(k, v)| (k.into_owned(), v.into_owned()))
                        .collect()
                })
                .unwrap_or_default();
            let pairs: Vec<(&str, &str)> = query.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            let header = |n: &str| {
                parts.headers.get(n).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string()
            };
            let path = parts.uri.path().to_string();
            let want = charming_rpg_storage::files::sign(
                &config,
                &header("host"),
                &charming_rpg_storage::files::Request {
                    method: parts.method.as_str(),
                    path: &path,
                    query: &pairs,
                    headers: &[],
                    payload: &body,
                },
                &header("x-amz-date"),
            );
            let authorised = want
                .iter()
                .any(|(k, v)| k == "authorization" && *v == header("authorization"));
            if !authorised {
                *no.lock().unwrap() += 1;
                return (StatusCode::FORBIDDEN, "<Error><Code>SignatureDoesNotMatch</Code></Error>".to_string()).into_response();
            }
            let mut objects = kept.lock().unwrap();
            let key = path.trim_start_matches("/tables/").to_string();
            match parts.method.as_str() {
                "PUT" => {
                    objects.insert(key, body);
                    (StatusCode::OK, String::new()).into_response()
                }
                "GET" if path == "/tables" => {
                    let keys: String = objects.keys().map(|k| format!("<Contents><Key>{k}</Key></Contents>")).collect();
                    (StatusCode::OK, format!("<ListBucketResult><IsTruncated>false</IsTruncated>{keys}</ListBucketResult>")).into_response()
                }
                "GET" | "HEAD" => match objects.get(&key) {
                    Some(bytes) => (StatusCode::OK, bytes.clone()).into_response(),
                    None => (StatusCode::NOT_FOUND, String::new()).into_response(),
                },
                "DELETE" => {
                    objects.remove(&key);
                    (StatusCode::NO_CONTENT, String::new()).into_response()
                }
                _ => (StatusCode::METHOD_NOT_ALLOWED, String::new()).into_response(),
            }
        }
    });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    StandIn {
        address,
        objects,
        refused,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_object_store_keeps_the_files_with_every_request_signed() {
    let store = stand_in().await;
    let files: Arc<dyn Files> = Arc::new(S3Files::new(s3(&store.address)).unwrap());
    let server = server(FilesConfig {
        store: Some(Arc::clone(&files)),
        ..FilesConfig::default()
    })
    .await;
    let asset = server.upload(png(), "Map").await;
    let hash = asset["hash"].as_str().unwrap().to_string();
    assert!(
        store
            .objects
            .lock()
            .unwrap()
            .contains_key(&format!("charming/{hash}"))
    );
    let (status, _, bytes) = server
        .send(
            "",
            "GET",
            &path_of(asset["url"].as_str().unwrap()),
            None,
            &[],
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(FileHash::of(&bytes).hex(), hash);
    let listed = tokio::task::spawn_blocking(move || files.list().unwrap())
        .await
        .unwrap();
    assert_eq!(listed, vec![FileHash::parse(&hash).unwrap()]);
    assert_eq!(*store.refused.lock().unwrap(), 0);

    // Keys which are not the store's are refused, and said so
    let mut wrong = s3(&store.address);
    wrong.secret_key = "not the secret".into();
    let wrong = S3Files::new(wrong).unwrap();
    let said = tokio::task::spawn_blocking(move || wrong.get(&FileHash::of(b"x")).unwrap_err().0)
        .await
        .unwrap();
    assert!(said.contains("403: SignatureDoesNotMatch"), "{said}");
    let _ = &server.worlds;
}

impl Server {
    async fn json(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Option<Value>,
        seat: Option<&str>,
    ) -> (StatusCode, Value) {
        let mut headers = vec![("content-type", "application/json")];
        if let Some(seat) = seat {
            headers.push(("charming-character", seat));
        }
        let (status, _, bytes) = self
            .send(
                token,
                method,
                path,
                body.map(|b| b.to_string().into_bytes()),
                &headers,
            )
            .await;
        (status, support::answer(&bytes))
    }

    async fn edit(&self, body: Value) -> Value {
        let (status, said) = self
            .json(&self.gm, "POST", "/api/v1/worlds/w/edits", Some(body), None)
            .await;
        assert_eq!(status, StatusCode::OK, "{said}");
        said
    }

    /// What a seat is given of the world's assets.
    async fn seen_by(&self, seat: &str) -> Value {
        let (status, said) = self
            .json(
                &self.player,
                "GET",
                "/api/v1/worlds/w/assets",
                None,
                Some(seat),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{said}");
        said
    }

    async fn log_of(&self, seat: &str) -> String {
        let (_, said) = self
            .json(
                &self.player,
                "GET",
                "/api/v1/worlds/w/log",
                None,
                Some(seat),
            )
            .await;
        said.to_string()
    }
}

#[tokio::test]
async fn a_picture_shown_to_one_seat_is_listed_and_logged_to_that_seat_alone() {
    let server = server(FilesConfig::default()).await;
    let letter = server.upload(png(), "The%20letter").await;
    let id = letter["id"].as_u64().unwrap();
    assert!(
        server.seen_by("red").await["assets"]
            .as_array()
            .unwrap()
            .is_empty(),
        "nothing shown yet"
    );
    let said = server
        .edit(json!({"kind": "show", "asset": id, "to": ["red"]}))
        .await;
    assert_eq!(said["kind"], "accepted", "{said}");

    let red = server.seen_by("red").await;
    assert_eq!(red["shown"], json!([id]));
    assert_eq!(red["assets"][0]["shown_to"], "you");
    assert_eq!(red["assets"][0]["label"], "The letter");
    let url = format!("/{}", red["assets"][0]["url"].as_str().unwrap());
    let (status, _, _) = server.send("", "GET", &url, None, &[]).await;
    assert_eq!(status, StatusCode::OK);
    let blue = server.seen_by("blue").await;
    assert_eq!(blue["assets"], json!([]));
    assert_eq!(blue["shown"], json!([]));
    assert!(
        server
            .log_of("red")
            .await
            .contains("The GM shows a picture: The letter.")
    );
    assert!(!server.log_of("blue").await.contains("The letter"));

    // The GM sees who it is shown to
    let (_, gm) = server
        .json(&server.gm, "GET", "/api/v1/worlds/w/assets", None, None)
        .await;
    let red_id = gm["assets"][0]["shown_to"][0].clone();
    assert!(red_id.is_u64(), "{gm}");

    // A sound is not a picture to show
    let silence = server.upload(wav(), "Silence").await["id"]
        .as_u64()
        .unwrap();
    let (status, said) = server
        .json(
            &server.gm,
            "POST",
            "/api/v1/worlds/w/edits",
            Some(json!({"kind": "show", "asset": silence})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("is a sound"),
        "{said}"
    );
}

#[tokio::test]
async fn a_portrait_is_listed_to_those_who_see_what_it_is_of() {
    let server = server(FilesConfig::default()).await;
    let face = server.upload(png(), "A%20face").await["id"]
        .as_u64()
        .unwrap();
    let other = server.upload(photo(), "Another").await["id"]
        .as_u64()
        .unwrap();
    server
        .edit(json!({"kind": "portrait", "entity": "lurker", "asset": face}))
        .await;
    assert_eq!(
        server.seen_by("red").await["assets"],
        json!([]),
        "the lurker is not seen"
    );

    // Red may use only a picture she may have, for herself alone
    let (status, said) = server
        .json(
            &server.player,
            "POST",
            "/api/v1/worlds/w/portrait",
            Some(json!({"asset": other})),
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    server
        .edit(json!({"kind": "show", "asset": other, "to": ["red"]}))
        .await;
    let (status, said) = server
        .json(
            &server.player,
            "POST",
            "/api/v1/worlds/w/portrait",
            Some(json!({"asset": other})),
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["kind"], "accepted", "{said}");
    let (_, said) = server
        .json(
            &server.player,
            "POST",
            "/api/v1/worlds/w/portrait",
            Some(json!({"entity": "blue", "asset": other})),
            Some("red"),
        )
        .await;
    assert_eq!(said["kind"], "rejected", "{said}");

    // Blue sees Red's face, though it was shown to Red alone
    let blue = server.seen_by("blue").await;
    assert_eq!(blue["assets"][0]["id"], other);
    assert_eq!(blue["assets"][0]["shown_to"], Value::Null);
    assert_eq!(
        blue["assets"][0]["portrait_of"].as_array().unwrap().len(),
        1
    );
}

#[tokio::test]
async fn a_sound_plays_for_the_table_from_where_it_has_got_to() {
    let server = server(FilesConfig::default()).await;
    let rain = server.upload(wav(), "Rain").await["id"].as_u64().unwrap();
    let map = server.upload(png(), "Map").await["id"].as_u64().unwrap();
    let play = |asset: u64, again: bool| json!({"asset": asset, "again": again, "volume": 60});
    let (status, said) = server
        .json(
            &server.gm,
            "PUT",
            "/api/v1/worlds/w/sound/music",
            Some(play(map, true)),
            None,
        )
        .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a picture is no sound: {said}"
    );
    let (status, said) = server
        .json(
            &server.gm,
            "PUT",
            "/api/v1/worlds/w/sound/ambience",
            Some(play(rain, true)),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, _) = server
        .json(
            &server.gm,
            "PUT",
            "/api/v1/worlds/w/sound/chatter",
            Some(play(rain, true)),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "no such channel");
    let (status, _) = server
        .json(
            &server.player,
            "PUT",
            "/api/v1/worlds/w/sound/music",
            Some(play(rain, true)),
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "the GM's alone");

    // A player hears it from where it has got to, by its address
    server.now.fetch_add(1500, Ordering::SeqCst);
    let (_, heard) = server
        .json(
            &server.player,
            "GET",
            "/api/v1/worlds/w/sound",
            None,
            Some("red"),
        )
        .await;
    let ambience = &heard["playing"][0];
    assert_eq!(ambience["channel"], "ambience");
    assert_eq!(ambience["at"], 1500);
    assert_eq!(ambience["volume"], 60);
    assert_eq!(heard["listening"], Value::Null, "the GM's to know");
    let url = format!("/{}", ambience["url"].as_str().unwrap());
    let (status, _, _) = server.send("", "GET", &url, None, &[]).await;
    assert_eq!(status, StatusCode::OK);

    // Played once, it is over after its second
    server
        .json(
            &server.gm,
            "PUT",
            "/api/v1/worlds/w/sound/effects",
            Some(play(rain, false)),
            None,
        )
        .await;
    let (_, heard) = server
        .json(&server.gm, "GET", "/api/v1/worlds/w/sound", None, None)
        .await;
    assert_eq!(heard["playing"].as_array().unwrap().len(), 2);
    server.now.fetch_add(1000, Ordering::SeqCst);
    let (_, heard) = server
        .json(&server.gm, "GET", "/api/v1/worlds/w/sound", None, None)
        .await;
    assert_eq!(heard["playing"].as_array().unwrap().len(), 1, "{heard}");

    // Who has sound on, for the GM, who is told as it changes, and not as
    // a page says the same again
    let mut told = server.worlds.subscribe("w").unwrap();
    let listen = |on: bool| {
        server.json(
            &server.player,
            "POST",
            "/api/v1/worlds/w/sound/listening",
            Some(json!({"on": on})),
            Some("red"),
        )
    };
    listen(true).await;
    let notice = told.try_recv().unwrap();
    assert_eq!(notice.changes, ["sound"]);
    assert!(notice.secret, "the GM's alone");
    listen(true).await;
    assert!(told.try_recv().is_err(), "nothing new");
    let (_, heard) = server
        .json(&server.gm, "GET", "/api/v1/worlds/w/sound", None, None)
        .await;
    assert_eq!(heard["listening"], json!([{"who": "Red", "on": true}]));

    let (_, stopped) = server
        .json(&server.gm, "DELETE", "/api/v1/worlds/w/sound", None, None)
        .await;
    assert_eq!(stopped["stopped"], true);
    let (_, heard) = server
        .json(&server.gm, "GET", "/api/v1/worlds/w/sound", None, None)
        .await;
    assert_eq!(heard["playing"], json!([]));
}
