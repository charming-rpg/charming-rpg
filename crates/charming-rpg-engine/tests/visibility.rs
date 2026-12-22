//! What each viewer can see (see Visibility in docs/engine/visibility.md), in a small game system, so
//! nothing here depends on how "Uugh!" is written.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::world::EntityId;
use charming_rpg_engine::{Game, PanelModel, ViewError, Viewer};

mod support;
use support::world;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "PUBLIC" {
    type    = number
    default = 1
  }
  attribute "SECRET" {
    type    = number
    default = 2
    logged  = true
    visible = false
  }
  attribute "PRIVATE" {
    type    = number
    default = 3
    logged  = true
    visible = viewer == self
  }
  attribute "BROKEN" {
    type    = number
    default = 4
    visible = 1 / (self.PUBLIC - 1) > 0
  }
  attribute "WOUNDS" {
    type    = number
    default = 0
    logged  = true
  }
  attribute "LOOKS" {
    type    = string
    default = "Grey"
  }
  derived "TWICE" {
    value   = self.SECRET * 2
    visible = false
  }
}
entity_type "mob" {
  extends            = being
  attributes_visible = false
  attribute "SIZE" {
    type    = number
    default = 1
    visible = true
  }
}
entity_type "boss" {
  extends = mob
}
entity_type "thing" {
  visible = !self.CONCEALED
  attribute "CONCEALED" {
    type    = bool
    default = false
    hidden  = true
  }
}
entity_type "gem" {
  extends = thing
}
action "search" {
  label = "Search"
  actor = being
  message = "${self.name} find ${entity.gem.name}."
  effect "set" {
    attribute = entity.gem.CONCEALED
    value     = false
  }
}
action "strain" {
  label = "Strain"
  actor = being
  effect "change" {
    attribute = self.SECRET
    by        = 1
  }
  effect "change" {
    attribute = self.PRIVATE
    by        = 1
  }
}
action "poke" {
  label = "Poke"
  actor = being
  effect "change" {
    attribute = entity.rat.WOUNDS
    by        = 1
  }
}
action "take" {
  label = "Take ${input.target.name}"
  actor = being
  input "target" {
    select {
      from = thing
      in   = self.location
    }
  }
  message = "${self.name} take ${input.target.name}."
}
panel "sheet" {
  kind = "attributes"
}
panel "here" {
  kind = "entity_list"
  list "Here" {
    select {
      in = subject.location
    }
  }
}
panel "log" {
  kind = "log"
}
panel "private_note" {
  kind    = "summary"
  title   = "Note"
  visible = viewer == subject
}
panel "broken_note" {
  kind    = "summary"
  title   = "Broken"
  visible = 1 / (subject.PUBLIC - 1) > 0
}
view "being" {
  subject_type = being
  panels       = [sheet, here, log]
}
view "notes" {
  subject_type = being
  panels       = [private_note, broken_note]
}
view "journal" {
  subject_type = being
  panels       = [private_note]
  visible      = viewer == subject
}
view "own_page" {
  subject_type = gem
  panels       = [sheet]
  visible      = false
}
view "public_page" {
  subject_type = gem
  panels       = [sheet]
}
scenario "t" {
  name    = "T"
  system  = s
  players = [ann, bob]
}
entity "room" {
  type = place
}
entity "ann" {
  type     = being
  location = room
}
entity "bob" {
  type     = being
  location = room
}
entity "rat" {
  type     = mob
  location = room
}
entity "boss" {
  type     = boss
  location = room
}
entity "guards" {
  type = place
  name = "Temple guards"
}
entity "gem" {
  type      = gem
  name      = "Gem"
  location  = room
  CONCEALED = true
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn seen(game: &Game<MemoryStorage>, of: EntityId, viewer: Viewer) -> Vec<String> {
    let view = game.view_for("being", Some(of), viewer).unwrap();
    let mut out = Vec::new();
    for panel in view.panels {
        match panel {
            PanelModel::Attributes { rows, .. } => out.extend(rows.into_iter().map(|r| r.label)),
            PanelModel::EntityList { lists, .. } => {
                out.extend(lists.into_iter().flat_map(|l| l.names));
            }
            _ => {}
        }
    }
    out
}

fn ids(game: &Game<MemoryStorage>) -> (EntityId, EntityId, EntityId) {
    let id = |key| game.by_key(key).unwrap();
    (id("ann"), id("bob"), id("gem"))
}

#[test]
fn an_attribute_shows_to_those_it_says() {
    let game = game();
    let (ann, bob, _) = ids(&game);
    let own = seen(&game, ann, Viewer::player(Some(ann)));
    assert!(own.contains(&"PUBLIC".to_string()) && own.contains(&"PRIVATE".to_string()));
    assert!(!own.contains(&"SECRET".to_string()));
    assert!(!own.contains(&"TWICE".to_string()), "derived too");

    let other = seen(&game, ann, Viewer::player(Some(bob)));
    assert!(other.contains(&"PUBLIC".to_string()));
    assert!(!other.contains(&"PRIVATE".to_string()));
}

#[test]
fn the_gm_sees_everything_from_any_seat() {
    let game = game();
    let (ann, bob, _) = ids(&game);
    for viewer in [Viewer::gm(Some(bob)), Viewer::gm(None)] {
        let all = seen(&game, ann, viewer);
        for name in ["SECRET", "PRIVATE", "TWICE", "Gem"] {
            assert!(all.contains(&name.to_string()), "{name}: {all:?}");
        }
    }
}

#[test]
fn a_type_can_keep_its_attributes_private_by_default() {
    let game = game();
    let (ann, _, _) = ids(&game);
    let viewer = Viewer::player(Some(ann));
    let shows = |key: &str, what: &str| {
        let sheet = seen(&game, game.by_key(key).unwrap(), viewer);
        sheet.contains(&what.to_string())
    };
    // On a parent's attribute, it is the entity's own type which counts.
    assert!(shows("ann", "LOOKS"), "characters stay public");
    assert!(!shows("rat", "LOOKS"));
    assert!(!shows("boss", "LOOKS"), "a child type inherits it");
    assert!(shows("rat", "SIZE"), "an attribute can opt back in");
    assert!(shows("boss", "SIZE"));

    // Its name is still known: the mob is there, its sheet is not.
    assert!(game.can_see(game.by_key("rat").unwrap(), viewer));
    let all = seen(&game, game.by_key("rat").unwrap(), Viewer::gm(None));
    assert!(all.contains(&"LOOKS".to_string()), "{all:?}");
}

#[test]
fn a_private_mob_is_kept_out_of_the_log() {
    let mut game = game();
    let (ann, _, _) = ids(&game);
    let by = charming_rpg_engine::timeline::Answerer::Player;
    game.submit_as(Some(ann), "poke", &BTreeMap::new(), by)
        .unwrap();
    let shown = game.event_log_after_for(0, Viewer::player(Some(ann)));
    assert!(!shown.iter().any(|l| l.contains("WOUNDS")), "{shown:?}");
    let all = game.event_log_after_for(0, Viewer::gm(None));
    assert!(all.iter().any(|l| l.contains("WOUNDS")), "{all:?}");
}

#[test]
fn a_panel_shows_to_those_it_says() {
    let game = game();
    let (ann, bob, _) = ids(&game);
    let panels = |viewer| game.view_for("notes", Some(ann), viewer).unwrap().panels;
    assert_eq!(panels(Viewer::player(Some(ann))).len(), 1);
    assert_eq!(panels(Viewer::player(Some(bob))).len(), 0);
    assert_eq!(
        panels(Viewer::gm(None)).len(),
        2,
        "the GM, even if it fails"
    );
}

#[test]
fn a_view_shows_to_those_it_says_and_is_otherwise_not_there() {
    let game = game();
    let (ann, bob, _) = ids(&game);
    assert!(game.can_see_view("journal", Some(ann), Viewer::player(Some(ann))));
    assert!(!game.can_see_view("journal", Some(ann), Viewer::player(Some(bob))));
    assert!(game.can_see_view("journal", Some(ann), Viewer::gm(None)));
    assert!(!game.can_see_view("journal", None, Viewer::player(Some(ann))));
    let refused = game.view_for("journal", Some(ann), Viewer::player(Some(bob)));
    assert_eq!(refused.unwrap_err(), ViewError::NoView("journal".into()));
}

/// Why a view shows nothing says which kind of answer it is, so the server
/// can say "not found" to one and "bad request" to another.
#[test]
fn a_view_which_shows_nothing_says_why() {
    let game = game();
    let (ann, _, gem) = ids(&game);
    let gm = Viewer::gm(None);
    assert_eq!(
        game.view_for("being", Some(gem), gm).unwrap_err(),
        ViewError::Refused("view `being` shows being entities".into())
    );
    assert_eq!(
        game.view_for("being", None, gm).unwrap_err(),
        ViewError::Refused("view `being` needs an entity to show".into())
    );
    assert_eq!(
        game.look_for(EntityId(999_999), gm).unwrap_err(),
        ViewError::NotFound("that entity does not exist".into())
    );
    assert!(game.view_for("being", Some(ann), gm).is_ok());
}

#[test]
fn looking_uses_the_first_view_the_viewer_can_see() {
    let mut game = game();
    let (ann, _, gem) = ids(&game);
    let by = charming_rpg_engine::timeline::Answerer::Player;
    game.submit_as(Some(ann), "search", &BTreeMap::new(), by)
        .unwrap();
    let viewer = Viewer::player(Some(ann));
    let plain = game.view_for("public_page", Some(gem), viewer).unwrap();
    assert_eq!(game.look_for(gem, viewer).unwrap(), plain);
}

#[test]
fn a_visible_which_fails_keeps_the_secret() {
    let game = game();
    let (ann, _, _) = ids(&game);
    let own = seen(&game, ann, Viewer::player(Some(ann)));
    assert!(!own.contains(&"BROKEN".to_string()), "{own:?}");
}

#[test]
fn an_entity_nobody_can_see_is_nowhere_until_the_rules_reveal_it() {
    let mut game = game();
    let (ann, _, gem) = ids(&game);
    let viewer = Viewer::player(Some(ann));
    assert!(!game.can_see(gem, viewer));
    assert!(!seen(&game, ann, viewer).contains(&"Gem".to_string()));
    assert!(!game.nearby_for(ann).contains(&gem));
    let labels = |g: &Game<MemoryStorage>| -> Vec<String> {
        g.actions_for(ann).into_iter().map(|o| o.label).collect()
    };
    assert!(!labels(&game).contains(&"Take Gem".to_string()));

    game.submit_as(
        Some(ann),
        "search",
        &BTreeMap::new(),
        charming_rpg_engine::timeline::Answerer::Player,
    )
    .unwrap();
    assert!(game.can_see(gem, viewer));
    assert!(game.nearby_for(ann).contains(&gem));
    assert!(labels(&game).contains(&"Take Gem".to_string()));
}

#[test]
fn a_name_ending_in_s_owns_with_the_apostrophe_alone() {
    use charming_rpg_engine::timeline::Segment::{Entity, Text};
    let game = game();
    let (_, _, gem) = ids(&game);
    let guards = game.by_key("guards").unwrap();
    let turn = |who| vec![Entity(who), Text("'s turn.".into())];
    let gm = Viewer::gm(None);
    assert_eq!(game.render_for(&turn(guards), gm), "Temple guards' turn.");
    assert_eq!(game.render_for(&turn(gem), gm), "Gem's turn.");
    // What follows is its own again: only the one "'s" after the name
    let both = vec![
        Entity(guards),
        Text("'s turn. ".into()),
        Entity(gem),
        Text("'s.".into()),
    ];
    assert_eq!(game.render_for(&both, gm), "Temple guards' turn. Gem's.");
}

#[test]
fn a_type_inherits_who_can_see_it() {
    let game = game();
    let gem_type = &game
        .world()
        .entity(game.by_key("gem").unwrap())
        .unwrap()
        .entity_type;
    assert_eq!(gem_type, "gem");
    assert!(game.definition().visible_of(gem_type).is_some());
}

#[test]
fn the_log_keeps_what_a_viewer_cannot_see() {
    let mut game = game();
    let (ann, bob, gem) = ids(&game);
    let by = charming_rpg_engine::timeline::Answerer::Player;
    game.submit_as(Some(ann), "strain", &BTreeMap::new(), by)
        .unwrap();
    let log = game.event_log_after_for(0, Viewer::player(Some(bob)));
    assert!(!log.iter().any(|l| l.contains("SECRET")), "{log:?}");
    assert!(!log.iter().any(|l| l.contains("PRIVATE")), "{log:?}");
    let own = game.event_log_after_for(0, Viewer::player(Some(ann)));
    assert!(own.iter().any(|l| l.contains("PRIVATE")), "{own:?}");
    assert!(!own.iter().any(|l| l.contains("SECRET")), "{own:?}");
    let all = game.event_log_after_for(0, Viewer::gm(None));
    assert!(all.iter().any(|l| l.contains("SECRET")), "{all:?}");

    // A name is kept the same way, whatever the rest of the line says.
    let message = vec![charming_rpg_engine::timeline::Segment::Entity(gem)];
    assert_eq!(
        game.render_for(&message, Viewer::player(Some(ann))),
        "Something"
    );
    assert_eq!(game.render_for(&message, Viewer::gm(None)), "Gem");
    // What it owns is not "Something's": a player is told of an unseen creature
    use charming_rpg_engine::timeline::Segment::{Entity, Text};
    let turn = vec![Entity(gem), Text("'s turn.".into())];
    assert_eq!(
        game.render_for(&turn, Viewer::player(Some(ann))),
        "An unseen creature's turn."
    );
    let later = vec![
        Text("It is not your turn. It is ".into()),
        Entity(gem),
        Text("'s.".into()),
    ];
    assert_eq!(
        game.render_for(&later, Viewer::player(Some(ann))),
        "It is not your turn. It is an unseen creature's."
    );
    assert_eq!(game.render_for(&turn, Viewer::gm(None)), "Gem's turn.");
}

#[test]
fn looking_changes_nothing_on_the_timeline() {
    let game = game();
    let (ann, bob, _) = ids(&game);
    let before = game.timeline().unwrap().len();
    seen(&game, ann, Viewer::player(Some(bob)));
    assert_eq!(game.timeline().unwrap().len(), before);
}

/// Cards seen by where they are (see Who sees into a container in
/// DSL.md).
const CARDS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "card" {
  visible = false
}
entity_type "marked" {
  extends = card
  visible = viewer == entity.bob
}
entity_type "player" {
  container "hand" {
    holds            = card
    contents_visible = viewer == self
  }
  container "discard" {
    holds            = card
    contents_visible = true
  }
  container "deck" {
    holds = card
  }
}
scenario "sc" {
  name    = "Sc"
  system  = s
  players = [ann, bob]
}
entity "table" {
  type = place
}
entity "ann" {
  type     = player
  location = table
}
entity "bob" {
  type     = player
  location = table
}
entity "held" {
  type     = card
  location = ann
  holder   = "hand"
}
entity "thrown" {
  type     = card
  location = ann
  holder   = "discard"
}
entity "hidden" {
  type     = card
  location = ann
  holder   = "deck"
}
entity "marked" {
  type     = marked
  location = ann
  holder   = "hand"
}
"#;

#[test]
fn a_container_says_who_sees_into_it() {
    let game = world(CARDS, 0);
    let key = |k: &str| game.by_key(k).unwrap();
    let (ann, bob) = (
        Viewer::player(Some(key("ann"))),
        Viewer::player(Some(key("bob"))),
    );
    assert!(game.can_see(key("held"), ann));
    assert!(!game.can_see(key("held"), bob));
    assert!(game.can_see(key("thrown"), ann));
    assert!(game.can_see(key("thrown"), bob));
    // A container which does not say leaves it to the card.
    assert!(!game.can_see(key("hidden"), ann));
    // A card's own `visible` lets others see it as well.
    assert!(game.can_see(key("marked"), ann));
    assert!(game.can_see(key("marked"), bob));
    assert!(game.can_see(key("hidden"), Viewer::gm(None)));
}
