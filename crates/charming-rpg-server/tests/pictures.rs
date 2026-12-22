//! Pictures on layers (see Pictures on layers in docs/server/api-server.md): what is uploaded is
//! checked by its content, and a player is sent a tile only once a cell in it
//! is known, by the layer's sense.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::io::Cursor;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use image::{ImageFormat, Rgba, RgbaImage};
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_server::{Config, Worlds, router};

const SYSTEM: &str = r##"
system "s" {
  name    = "S"
  version = "0.1.0"
  space {
    unit  = "foot"
    units = "feet"
    sense "sight" {
      label = "Sight"
      light = true
    }
    sense "heat" {
      label = "Heat vision"
    }
  }
}

entity_type "place" {
  is_map = true
}

entity_type "being" {
  attribute "HOT" {
    type    = bool
    default = false
  }
  token {
    sees "sight" {
    }
    sees "heat" {
      when = self.HOT
    }
  }
}

panel "scene" {
  kind = "map"
  map  = subject.map
}

view "play" {
  subject = viewer
  panels  = [scene]
}
"##;

const SCENARIO: &str = r##"
scenario "pit" {
  name               = "Pit"
  version            = "0.1.0"
  system             = s
  min_system_version = "0.1.0"
  players            = [red, blue]
  gm                 = "manual"
}

map "hall" {
  type    = place
  name    = "Hall"
  grid    = "square"
  columns = 8
  rows    = 4
  scale   = 5
  ambient = 1
  fog     = "sight"
  image   = "maps/hall.png"

  layer "heatmap" {
    label = "Heatsense"
    sense = "heat"
    from  = "image"
  }

  layer "secret" {
    label   = "Secretmap"
    visible = false
    image   = "maps/hall.png"
  }

  wall {
    points = [point(4, 0), point(4, 4)]
  }
}

map "open" {
  type    = place
  name    = "Open"
  grid    = "square"
  columns = 8
  rows    = 4
  scale   = 5
  image   = "maps/open.png"
}

entity "red" {
  type     = being
  name     = "Red"
  location = hall
  at       = point(1, 1)
}

entity "blue" {
  type     = being
  name     = "Blue"
  location = hall
  at       = point(6, 2)
  HOT      = true
}
"##;

/// Red on the left half and blue on the right, 80 by 40, so a tile says
/// what it shows.
fn two_halves() -> Vec<u8> {
    let picture = RgbaImage::from_fn(80, 40, |x, _| {
        if x < 40 {
            Rgba([200, 0, 0, 255])
        } else {
            Rgba([0, 0, 200, 255])
        }
    });
    let mut bytes = Vec::new();
    picture
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

struct Server {
    router: Router,
    worlds: Arc<Worlds>,
    _dir: tempfile::TempDir,
    player: String,
    gm: String,
}

async fn server() -> Server {
    let dir = tempfile::tempdir().unwrap();
    let content = dir.path().join("content");
    let system = content.join("systems/s");
    let scenario = content.join("scenarios/pit");
    std::fs::create_dir_all(&system).unwrap();
    std::fs::create_dir_all(scenario.join("maps")).unwrap();
    std::fs::write(system.join("system.charmrpg"), SYSTEM).unwrap();
    std::fs::write(scenario.join("scenario.charmrpg"), SCENARIO).unwrap();
    std::fs::write(scenario.join("maps/hall.png"), two_halves()).unwrap();
    std::fs::write(scenario.join("maps/open.png"), two_halves()).unwrap();
    let worlds = Worlds::new(Config {
        content,
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: None,
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap();
    let worlds = Arc::new(worlds);
    let mut server = Server {
        router: router(Arc::clone(&worlds)),
        worlds,
        _dir: dir,
        player: String::new(),
        gm: String::new(),
    };
    let body = json!({ "id": "w", "system": "s", "scenario": "pit", "seed": 1 });
    let (status, bytes) = server
        .send(
            "",
            "POST",
            "/worlds",
            Some(body.to_string().into_bytes()),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let made: Value = serde_json::from_slice(&bytes).unwrap();
    server.player = made["tokens"]["player"].as_str().unwrap().to_string();
    server.gm = made["tokens"]["gm"].as_str().unwrap().to_string();
    server
}

impl Server {
    async fn send(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        seat: Option<&str>,
    ) -> (StatusCode, Vec<u8>) {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("/api/v1{path}"))
            .header("content-type", "application/json");
        if !token.is_empty() {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        if let Some(seat) = seat {
            request = request.header("charming-character", seat);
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
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, bytes.to_vec())
    }

    async fn red(&self, path: &str) -> (StatusCode, Vec<u8>) {
        self.send(
            &self.player,
            "GET",
            &format!("/worlds/w{path}"),
            None,
            Some("red"),
        )
        .await
    }

    async fn gm_json(&self, path: &str) -> Value {
        let (status, bytes) = self
            .send(&self.gm, "GET", &format!("/worlds/w{path}"), None, None)
            .await;
        assert_eq!(status, StatusCode::OK);
        serde_json::from_slice(&bytes).unwrap()
    }

    async fn upload(&self, bytes: Vec<u8>) -> (StatusCode, String) {
        let (status, answer) = self
            .send(&self.gm, "POST", "/worlds/w/assets", Some(bytes), None)
            .await;
        (status, String::from_utf8_lossy(&answer).to_string())
    }

    async fn map_id(&self, name: &str) -> u64 {
        let maps = self.gm_json("/maps").await;
        let list = maps["maps"].as_array().unwrap();
        list.iter().find(|m| m["name"] == name).unwrap()["id"]
            .as_u64()
            .unwrap()
    }
}

fn layer<'a>(map: &'a Value, name: &str) -> Option<&'a Value> {
    let layers = map["layers"].as_array().unwrap();
    layers.iter().find(|l| l["name"] == name)
}

fn numbers(picture: &Value) -> Vec<u64> {
    picture["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|run| {
            let start = run[0].as_u64().unwrap();
            start..start + run[1].as_u64().unwrap()
        })
        .collect()
}

#[tokio::test]
async fn a_tile_is_sent_only_once_a_cell_in_it_is_known() {
    let server = server().await;
    let hall = server.map_id("Hall").await;
    let (_, bytes) = server.red(&format!("/maps/{hall}")).await;
    let map: Value = serde_json::from_slice(&bytes).unwrap();
    let picture = &layer(&map, "image").unwrap()["picture"];
    // 8 cells by 4, 2 cells to a tile: 4 by 2, numbered along each row.
    assert_eq!(picture["across"], 4);
    assert_eq!(picture["down"], 2);
    assert_eq!(picture["whole"], false);
    let known = numbers(picture);
    assert_eq!(known, vec![0, 1, 4, 5], "the left of the wall: {picture}");
    let asset = picture["asset"].as_u64().unwrap();

    // Each one known comes, and shows the left of the picture.
    for tile in &known {
        let path = format!("/maps/{hall}/layers/image/tiles/{tile}");
        let (status, bytes) = server.red(&path).await;
        assert_eq!(status, StatusCode::OK, "{tile}");
        let shown = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert_eq!(shown.dimensions(), (20, 20));
        assert!(
            shown.pixels().all(|p| p[0] == 200),
            "no blue in tile {tile}"
        );
    }
    // Past the wall, off the map, and the whole picture: as if not there.
    for tile in [2, 3, 6, 7, 8, 99] {
        let path = format!("/maps/{hall}/layers/image/tiles/{tile}");
        assert_eq!(server.red(&path).await.0, StatusCode::NOT_FOUND, "{tile}");
    }
    assert_eq!(
        server.red(&format!("/assets/{asset}")).await.0,
        StatusCode::NOT_FOUND,
        "under fog a player gets no whole picture"
    );
    // The GM has all of it.
    let (status, whole) = server
        .send(
            &server.gm,
            "GET",
            &format!("/worlds/w/assets/{asset}"),
            None,
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(whole, two_halves());
    // Opened on its own, nothing in a picture runs (see What players send
    // in BACKLOG.md)
    let answer = server
        .router
        .clone()
        .oneshot(
            Request::get(format!("/api/v1/worlds/w/assets/{asset}"))
                .header("authorization", format!("Bearer {}", server.gm))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(answer.headers()["x-content-type-options"], "nosniff");
    assert_eq!(
        answer.headers()["content-security-policy"],
        "default-src 'none'; style-src 'unsafe-inline'; sandbox"
    );
    let path = format!("/worlds/w/maps/{hall}/layers/image/tiles/2");
    assert_eq!(
        server.send(&server.gm, "GET", &path, None, None).await.0,
        StatusCode::OK
    );
}

/// A picture is cut once, however many ask for its tiles together, and only
/// a few are cut or decoded at once (see Pictures on layers in docs/server/api-server.md).
#[tokio::test]
async fn tiles_asked_for_together_cut_their_picture_once() {
    let server = server().await;
    let hall = server.map_id("Hall").await;
    let path = |n: u32| format!("/worlds/w/maps/{hall}/layers/image/tiles/{n}");
    let server = &server;
    let ask = |p: String| async move { server.send(&server.gm, "GET", &p, None, None).await };
    let (a, b, c, d) = tokio::join!(ask(path(0)), ask(path(1)), ask(path(4)), ask(path(5)));
    for (status, _) in [a, b, c, d] {
        assert_eq!(status, StatusCode::OK);
    }
    assert_eq!(server.worlds.picture_work().cuts(), 1);
    // Once cut, asking again cuts nothing
    let (status, _) = server.send(&server.gm, "GET", &path(2), None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(server.worlds.picture_work().cuts(), 1);
}

#[tokio::test]
async fn a_stored_picture_which_cannot_be_cut_is_the_servers_fault() {
    let server = server().await;
    let hall = server.map_id("Hall").await;
    // The picture was good when it was kept; the file store has since
    // damaged it, as a broken disc would.
    let hash: String = rusqlite::Connection::open(server._dir.path().join("worlds/w.db"))
        .unwrap()
        .query_row("SELECT hash FROM assets", [], |row| row.get(0))
        .unwrap();
    let kept = server
        ._dir
        .path()
        .join("worlds/files")
        .join(&hash[..2])
        .join(&hash);
    std::fs::write(kept, b"\x89PNG\r\n\x1a\n\0\0").unwrap();
    let path = format!("/worlds/w/maps/{hall}/layers/image/tiles/0");
    let (status, said) = server.send(&server.gm, "GET", &path, None, None).await;
    let said = String::from_utf8_lossy(&said);
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{said}");
    assert!(said.contains("could not be cut"), "{said}");
}

#[tokio::test]
async fn a_layer_someone_may_not_see_is_not_named_and_its_tiles_are_not_there() {
    let server = server().await;
    let hall = server.map_id("Hall").await;
    let (_, bytes) = server.red(&format!("/maps/{hall}")).await;
    let text = String::from_utf8_lossy(&bytes).to_string();
    for secret in [
        "Heatsense",
        "heatmap",
        "Secretmap",
        "maps/hall.png",
        "hall.png",
    ] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
    for name in ["heatmap", "secret"] {
        let path = format!("/maps/{hall}/layers/{name}/tiles/0");
        assert_eq!(server.red(&path).await.0, StatusCode::NOT_FOUND, "{name}");
    }

    // Blue has heat, and the same picture by `from`, in what heat finds.
    let (_, bytes) = server
        .send(
            &server.player,
            "GET",
            &format!("/worlds/w/maps/{hall}"),
            None,
            Some("blue"),
        )
        .await;
    let map: Value = serde_json::from_slice(&bytes).unwrap();
    let picture = &layer(&map, "heatmap").unwrap()["picture"];
    assert_eq!(numbers(picture), vec![2, 3, 6, 7], "{picture}");
}

#[tokio::test]
async fn with_no_fog_the_whole_picture_is_theirs_who_know_the_map() {
    let server = server().await;
    let open = server.map_id("Open").await;
    let red = server.gm_json("/entities").await;
    let red = red["entities"].as_array().unwrap();
    let red = red.iter().find(|e| e["name"] == "Red").unwrap()["id"].clone();
    let asset = {
        let map = server.gm_json(&format!("/maps/{open}")).await;
        layer(&map, "image").unwrap()["picture"]["asset"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(
        server.red(&format!("/assets/{asset}")).await.0,
        StatusCode::NOT_FOUND,
        "Red does not know of that map"
    );
    let body = json!({"kind": "move", "entity": red, "to": open}).to_string();
    let (status, _) = server
        .send(
            &server.gm,
            "POST",
            "/worlds/w/edits",
            Some(body.into_bytes()),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, bytes) = server.red(&format!("/maps/{open}")).await;
    let map: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(layer(&map, "image").unwrap()["picture"]["whole"], true);
    assert_eq!(
        server.red(&format!("/assets/{asset}")).await.0,
        StatusCode::OK
    );
    let path = "/worlds/w/assets".to_string();
    let (status, _) = server
        .send(
            &server.player,
            "POST",
            &path,
            Some(two_halves()),
            Some("red"),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_gm_gives_a_layer_an_uploaded_picture() {
    let server = server().await;
    let hall = server.map_id("Hall").await;
    let (status, answer) = server.upload(two_halves()).await;
    assert_eq!(status, StatusCode::CREATED, "{answer}");
    let made: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(made["width"], 80);
    let id = made["id"].as_u64().unwrap();
    let edit = |image: u64| {
        json!({"kind": "layer", "map": hall, "name": "notes", "add": {"image": image}})
            .to_string()
            .into_bytes()
    };
    let (status, _) = server
        .send(&server.gm, "POST", "/worlds/w/edits", Some(edit(999)), None)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "no such picture");
    let (status, bytes) = server
        .send(&server.gm, "POST", "/worlds/w/edits", Some(edit(id)), None)
        .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    let map = server.gm_json(&format!("/maps/{hall}")).await;
    assert_eq!(layer(&map, "notes").unwrap()["picture"]["asset"], id);
}

/// A world's picture is removed by its GM, once nothing uses it: one on a
/// layer is refused with what uses it, and a player cannot.
#[tokio::test]
async fn the_gm_removes_a_picture_nothing_uses() {
    let server = server().await;
    let hall = server.map_id("Hall").await;
    let (_, answer) = server.upload(two_halves()).await;
    let id = serde_json::from_str::<Value>(&answer).unwrap()["id"]
        .as_u64()
        .unwrap();
    let path = format!("/worlds/w/assets/{id}");
    let layered = json!({"kind": "layer", "map": hall, "name": "notes", "add": {"image": id}})
        .to_string()
        .into_bytes();
    let (status, _) = server
        .send(&server.gm, "POST", "/worlds/w/edits", Some(layered), None)
        .await;
    assert_eq!(status, StatusCode::OK);

    // In use on a layer, it stays, and the reason says where
    let (status, said) = server.send(&server.gm, "DELETE", &path, None, None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let said = String::from_utf8_lossy(&said);
    assert!(said.contains("layer notes of the map Hall"), "{said}");
    assert_eq!(
        server.gm_json("/assets").await["assets"]
            .as_array()
            .unwrap()
            .len(),
        3
    );

    // A player may not remove one
    let (status, _) = server
        .send(&server.player, "DELETE", &path, None, Some("red"))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Taken off the layer, it goes, and the room is the world's again
    let off = json!({"kind": "layer", "map": hall, "name": "notes", "set": {"image": 0}})
        .to_string()
        .into_bytes();
    let (status, said) = server
        .send(&server.gm, "POST", "/worlds/w/edits", Some(off), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&said));
    let (status, said) = server.send(&server.gm, "DELETE", &path, None, None).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&said));
    let listed = server.gm_json("/assets").await;
    assert!(
        listed["assets"]
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a["id"] != id),
        "{listed}"
    );
    let (status, _) = server.send(&server.gm, "DELETE", &path, None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // One shown to players stays until it is hidden
    let (_, answer) = server.upload(two_halves()).await;
    let shown = serde_json::from_str::<Value>(&answer).unwrap()["id"]
        .as_u64()
        .unwrap();
    let path = format!("/worlds/w/assets/{shown}");
    let edit = |kind: &str| {
        json!({"kind": kind, "asset": shown})
            .to_string()
            .into_bytes()
    };
    let (status, _) = server
        .send(
            &server.gm,
            "POST",
            "/worlds/w/edits",
            Some(edit("show")),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, said) = server.send(&server.gm, "DELETE", &path, None, None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(String::from_utf8_lossy(&said).contains("shown to players"));
    let (status, _) = server
        .send(
            &server.gm,
            "POST",
            "/worlds/w/edits",
            Some(edit("hide")),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = server.send(&server.gm, "DELETE", &path, None, None).await;
    assert_eq!(status, StatusCode::OK);
}

/// A PNG's bytes, with a chunk's length, type, data and its checksum.
fn chunk(name: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(name);
    out.extend_from_slice(data);
    let mut crc = 0xffff_ffff_u32;
    for byte in name.iter().chain(data) {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    out.extend_from_slice(&(!crc).to_be_bytes());
    out
}

/// A tiny file saying it is this many pixels square: a decompression bomb, as
/// reading it in full would want gigabytes.
fn bomb(side: u32) -> Vec<u8> {
    let mut header = side.to_be_bytes().to_vec();
    header.extend_from_slice(&side.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    png.extend(chunk(b"IHDR", &header));
    png.extend(chunk(
        b"IDAT",
        &[0x78, 0x9c, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01],
    ));
    png.extend(chunk(b"IEND", &[]));
    png
}

#[tokio::test]
async fn what_is_not_a_good_picture_is_refused_by_its_content() {
    let server = server().await;
    let good = two_halves();
    let mut truncated = good.clone();
    truncated.truncate(good.len() / 2);
    let mut scribbled = good.clone();
    let middle = good.len() / 2;
    scribbled[middle..middle + 16].fill(0xff);
    for (bytes, says) in [
        (
            b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec(),
            "not a picture or a sound",
        ),
        (
            b"GIF89a\x01\x00\x01\x00\x00\x00\x00;".to_vec(),
            "not a picture or a sound",
        ),
        (Vec::new(), "not a picture or a sound"),
        (bomb(60_000), "at most"),
        (bomb(16_000), "at most"),
        (truncated, "damaged"),
        (scribbled, "damaged"),
        (vec![0xff, 0xd8, 0xff, 0xe0, 0, 0], "damaged"),
        (b"RIFF\x10\x00\x00\x00WEBPVP8 ".to_vec(), "damaged"),
    ] {
        let (status, answer) = server.upload(bytes).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
        assert!(answer.contains(says), "{says}: {answer}");
    }
    // A picture past its own limit is refused by the check, below a
    // sound's; too many bytes for either never reach it.
    let mut large = bomb(100);
    large.resize(17 * 1024 * 1024, 0);
    let (status, answer) = server.upload(large).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    assert!(answer.contains("at most 16 MB"), "{answer}");
    let (status, _) = server.upload(vec![0; 33 * 1024 * 1024]).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}
