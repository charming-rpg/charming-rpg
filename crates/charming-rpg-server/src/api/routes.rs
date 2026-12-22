//! The API's paths, by area, and what wraps every request to them.

use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::StatusCode;
use axum::routing::{delete, get, patch, post, put};

use crate::files::MAX_SOUND;
use crate::version::VersionInfo;
use crate::web;
use crate::worlds::Worlds;

use super::account::{auth_info, exchange, login, me, refresh, sign_out};
use super::asks::{
    answer_ask, approve_ask_request, ask, ask_choices, ask_for, ask_requests, asked_lately, decks,
    open_asks, refuse_ask_request, request_ask, secret_choices, withdraw_ask,
};
use super::chapters::{check_scenario, run_event, scenarios, start_scenario};
use super::drafts::{
    choose, create_draft, creation_rules, explain_draft, finish, list_drafts, reach, read_draft,
    remove_draft, roll, step_options,
};
use super::gm_edits::edit;
use super::layers::{change_layers, check_layers, layers};
use super::library::{
    create_character, list_characters, read_character, remove_character, update_character,
};
use super::maps::{
    add_asset, add_drawing, area, asset, choices, free_move, list_maps, map_hcl, measure, overlay,
    ping, reach as reach_map, read_map, reminder, reminders, remove_drawing, tile,
    triggers as triggers_on_map,
};
use super::members::{
    check_invitation, claim_seat, free_seat, invite, invites, join, join_by_code, members,
    remove_invite, remove_member, seats,
};
use super::offers::{
    accept_offer, check_take_back, offer_sheet, offers, one_offer, refuse_offer, send_back_offer,
    take_back,
};
use super::play::{
    actions, answer, answer_time, cancel_prompt, choosing, command, commands, decide_roll,
    deciding, log, prompt, restart, submit, summary, time, undo, undoable, view, views,
};
use super::records::{
    art, catalogue, entities, entity, events, explain, gives, history, look, nearby, timeline,
};
use super::turns::{encounter, end, endings, prepared, taking_part, treasure, turn, turn_help};
use super::users::{list_users, remove_user, set_blocked, set_gm, user_removal};
use super::worlds::{
    check, content, create_world, list_worlds, remove_next_session, remove_world, rename_world,
    reset_tokens, set_next_session,
};
use super::{
    ApiError, Json, agreements, api_version_header, archive_characters, archive_worlds, archives,
    assets, builder, chances, characters, cookies, designs, discord, doing_or_reading, drafts,
    edits, endings, given, graph, layout, levels, library, limits, maps, members, mine, players,
    pools, ready, recipes, records, refuse_bodies_without_a_token, refuse_while_stopping, removal,
    replays, safety, security_headers, sessions, sheets, sound, tables, telemetry, things,
    tilesets, welcome,
};

/// Some of the server's paths, before they are given its worlds.
type Routes = Router<Arc<Worlds>>;

pub fn router(worlds: Arc<Worlds>) -> Router {
    Router::new()
        .merge(page_routes())
        .merge(account_routes())
        .merge(library_routes())
        .merge(design_routes())
        .merge(world_routes())
        .merge(people_routes())
        .merge(play_routes())
        .merge(thing_routes())
        .merge(map_routes())
        .fallback(no_such_path)
        .method_not_allowed_fallback(method_not_allowed)
        // Innermost, as `replays` runs the request in a task of its own.
        .layer(axum::middleware::from_fn(doing_or_reading))
        // A request sent again after its answer was lost is answered as the
        // first was (see Requests sent again in docs/API.md).
        .layer(axum::middleware::from_fn_with_state(
            Arc::new(replays::Replays::open(&worlds.kept_answers_file())),
            replays::replay,
        ))
        .layer(axum::middleware::from_fn_with_state(
            Arc::clone(&worlds),
            refuse_bodies_without_a_token,
        ))
        // Outside those, which read the session as `Authorization` (see
        // Sessions in cookies in docs/server/signing-in.md).
        .layer(axum::middleware::from_fn_with_state(
            Arc::clone(&worlds),
            cookies::cookie_session,
        ))
        .layer(axum::middleware::from_fn_with_state(
            Arc::clone(&worlds),
            refuse_while_stopping,
        ))
        // Outermost, so a request which never finishes is given up on, while
        // one a client sent again still finishes and is kept.
        .layer(axum::middleware::from_fn_with_state(
            limits::REQUEST_TIME,
            limits::time_limit,
        ))
        .layer(axum::middleware::map_response(api_version_header))
        .layer(axum::middleware::from_fn_with_state(
            worlds.serves_tls(),
            security_headers,
        ))
        .layer(axum::Extension(web::PagePolicy::new(
            worlds.served().origin(),
        )))
        // Outermost of all, so its span covers everything the request does
        .layer(axum::middleware::from_fn(crate::telemetry::traced))
        .with_state(worlds)
}

/// The page itself, what it draws with, and the guides.
fn page_routes() -> Routes {
    // The page's own files, each at its path
    web::FILES
        .iter()
        .fold(Router::new(), |r, (path, _, _)| {
            r.route(path, get(web::page_file))
        })
        .route("/", get(web::index))
        .route("/art/{system}/{file}", get(art))
        .route("/files/{name}", get(assets::file))
        .route(
            "/api/v1/themes/{theme}/{file}",
            get(sheets::shared_theme_file),
        )
        .route(
            "/api/v1/systems/{system}/theme/{file}",
            get(sheets::system_theme_file),
        )
        .route("/api/v1/tilesets", get(tilesets::list))
        .route("/api/v1/tilesets/{set}/{file}", get(tilesets::picture))
        .route(
            "/api/v1/tilesets/{set}/small/{file}",
            get(tilesets::small_picture),
        )
        .route("/backdrop.webp", get(web::backdrop))
        .route("/icon.svg", get(web::icon_svg))
        .route("/icon-32.png", get(web::icon_32))
        .route("/icon-180.png", get(web::icon_180))
        .route("/help", get(crate::help::first))
        .route("/help/{guide}", get(crate::help::guide))
        .route("/auth/callback", get(web::index))
        .route("/api/v1/version", get(version))
        .route("/creation.wasm", get(web::module))
        .route("/maps.wasm", get(web::module))
        .route("/workshop.wasm", get(web::module))
}

/// Signing in, and the server's users.
fn account_routes() -> Routes {
    Router::new()
        .route("/api/v1/auth", get(auth_info))
        .route("/api/v1/auth/login", get(login))
        .route("/api/v1/auth/exchange", post(exchange))
        .route("/api/v1/auth/refresh", post(refresh))
        .route("/api/v1/auth/sign-out", post(sign_out))
        .route(
            "/api/v1/telemetry",
            post(telemetry::measured).layer(DefaultBodyLimit::max(telemetry::MAX_BODY)),
        )
        .route("/api/v1/me", get(me))
        .route("/api/v1/me/events", get(mine::my_events))
        .route("/api/v1/users", get(list_users))
        .route("/api/v1/users/{user}", delete(remove_user))
        .route("/api/v1/users/{user}/removal", get(user_removal))
        .route(
            "/api/v1/users/{user}/removal-request",
            get(removal::read_request)
                .put(removal::ask)
                .delete(removal::withdraw),
        )
        .route(
            "/api/v1/users/{user}/removal-request/turn-down",
            post(removal::turn_down),
        )
        .route("/api/v1/users/{user}/gm", put(set_gm))
        .route("/api/v1/users/{user}/blocked", put(set_blocked))
        .route(
            "/api/v1/keys",
            get(agreements::read_keys).post(agreements::add_key),
        )
        .route("/api/v1/keys/{key}", delete(agreements::remove_key))
        .route("/api/v1/welcome", get(welcome::read_page))
        .route("/api/v1/welcome/read", post(welcome::record_read))
        .route(
            "/api/v1/welcome/words",
            get(welcome::read_words).put(welcome::change_words),
        )
}

/// What a user keeps: characters, finished and in drafts, files and dice pools.
fn library_routes() -> Routes {
    Router::new()
        .route(
            "/api/v1/characters",
            get(list_characters).post(create_character),
        )
        .route("/api/v1/ready-made", get(ready::list).post(ready::take))
        .route(
            "/api/v1/characters/{character}",
            get(read_character)
                .put(update_character)
                .delete(remove_character),
        )
        .route("/api/v1/drafts", get(list_drafts).post(create_draft))
        .route(
            "/api/v1/drafts/{draft}",
            get(read_draft).delete(remove_draft),
        )
        .route("/api/v1/drafts/{draft}/finish", post(finish))
        .route("/api/v1/drafts/{draft}/levels", post(drafts::add_level))
        .route(
            "/api/v1/characters/{character}/attributes/{attribute}",
            axum::routing::put(library::write_attribute),
        )
        .route(
            "/api/v1/characters/{character}/portrait",
            axum::routing::put(library::set_portrait),
        )
        .route(
            "/api/v1/characters/{character}/shown",
            axum::routing::put(players::show_character),
        )
        .route("/api/v1/players", get(players::players))
        .route(
            "/api/v1/players/{player}/characters/{character}/sheet/{page}",
            get(players::player_sheet),
        )
        .route("/api/v1/things", get(things::things))
        .route(
            "/api/v1/characters/{character}/edit",
            post(edits::edit_character),
        )
        .route(
            "/api/v1/drafts/{draft}/clashes/{attribute}",
            axum::routing::put(edits::answer_clash),
        )
        .route(
            "/api/v1/characters/{character}/advance",
            post(levels::gain_on_character),
        )
        .route(
            "/api/v1/characters/{character}/levels/{level}/edit",
            post(levels::revise_on_character),
        )
        .route(
            "/api/v1/characters/{character}/levels/take-back",
            post(levels::take_back_on_character),
        )
        .route("/api/v1/drafts/{draft}/sheet", get(drafts::draft_sheet))
        .route(
            "/api/v1/drafts/{draft}/sheet/preview",
            post(drafts::draft_sheet_preview),
        )
        .route(
            "/api/v1/drafts/{draft}/sheet/{page}",
            get(drafts::draft_sheet_page),
        )
        .route(
            "/api/v1/characters/{character}/sheet/{page}",
            get(drafts::character_sheet),
        )
        .route(
            "/api/v1/drafts/{draft}/explain/{attribute}",
            get(explain_draft),
        )
        .route(
            "/api/v1/drafts/{draft}/steps/{step}",
            axum::routing::put(choose),
        )
        .route(
            "/api/v1/drafts/{draft}/steps/{step}/options",
            get(step_options),
        )
        .route("/api/v1/drafts/{draft}/steps/{step}/reach", post(reach))
        .route("/api/v1/drafts/{draft}/steps/{step}/roll", post(roll))
        .route("/api/v1/systems/{system}/creation", get(creation_rules))
        .route(
            "/api/v1/characters/{character}/download",
            get(archive_characters::download),
        )
        .route(
            "/api/v1/pools",
            get(pools::list_pools).post(pools::save_pool),
        )
        .route(
            "/api/v1/pools/{pool}",
            post(pools::rename_pool).delete(pools::remove_pool),
        )
        .route(
            "/api/v1/assets",
            get(assets::library)
                .post(assets::add_to_library)
                .layer(DefaultBodyLimit::max(MAX_SOUND + 1)),
        )
        .route("/api/v1/assets/links", post(assets::link_to_library))
        .route(
            "/api/v1/assets/{asset}",
            patch(assets::change_in_library).delete(assets::remove_from_library),
        )
        .route("/api/v1/assets/{asset}/fetch", post(assets::fetch_again))
}

/// The game content there is, and the workshop's designs.
fn design_routes() -> Routes {
    Router::new()
        .route("/api/v1/content", get(content))
        .route("/api/v1/content/check", post(check))
        .route("/api/v1/content/graph", get(graph::graph))
        .route("/api/v1/content/findings", get(graph::findings))
        .route("/api/v1/content/states", get(graph::states))
        .route("/api/v1/content/graph/block", get(graph::block))
        .route(
            "/api/v1/designs",
            get(designs::list_designs).post(designs::create_design),
        )
        .route(
            "/api/v1/designs/{design}",
            get(designs::read_design).delete(designs::remove_design),
        )
        .route(
            "/api/v1/designs/{design}/files/{*path}",
            axum::routing::put(designs::save_file).delete(designs::remove_file),
        )
        .route(
            "/api/v1/designs/upload",
            post(designs::upload_new).layer(DefaultBodyLimit::max(designs::MAX_UPLOAD)),
        )
        .route(
            "/api/v1/designs/{design}/upload",
            axum::routing::put(designs::upload_version)
                .layer(DefaultBodyLimit::max(designs::MAX_UPLOAD)),
        )
        .route(
            "/api/v1/designs/{design}/download",
            get(archives::download_design),
        )
        .route(
            "/api/v1/designs/{design}/check",
            post(designs::check_design),
        )
        .route("/api/v1/designs/{design}/play", post(designs::play))
        .route(
            "/api/v1/designs/{design}/publish",
            post(designs::publish).delete(designs::unpublish),
        )
        .route("/api/v1/designs/{design}/maps", get(builder::maps))
        .route(
            "/api/v1/designs/{design}/maps/edit",
            post(designs::draw_map),
        )
        .route(
            "/api/v1/designs/{design}/maps/doors",
            get(designs::draw_doors),
        )
        .route(
            "/api/v1/designs/{design}/maps/{map}/triggers",
            get(designs::draw_triggers),
        )
        .route(
            "/api/v1/designs/{design}/maps/take",
            post(designs::take_maps),
        )
        .route(
            "/api/v1/designs/{design}/encounters",
            get(builder::encounters),
        )
        .route(
            "/api/v1/designs/{design}/difficulty",
            post(builder::difficulty),
        )
        .route("/api/v1/designs/{design}/endings", get(endings::endings))
        .route(
            "/api/v1/designs/{design}/definitions/{definition}/card",
            get(endings::definition_card),
        )
        .route(
            "/api/v1/designs/{design}/endings/words",
            post(endings::words),
        )
        .route("/api/v1/designs/{design}/guide", get(recipes::guide))
        .route("/api/v1/designs/{design}/recipes", get(recipes::recipes))
        .route(
            "/api/v1/designs/{design}/recipes/{recipe}/made",
            post(recipes::made),
        )
        .route(
            "/api/v1/designs/{design}/party",
            axum::routing::put(builder::set_party),
        )
        .route(
            "/api/v1/designs/{design}/characters",
            get(characters::party),
        )
        .route(
            "/api/v1/designs/{design}/characters/{entity}/values/{attribute}",
            axum::routing::put(given::set_value).delete(given::remove_value),
        )
        .route(
            "/api/v1/designs/{design}/characters/{entity}/items",
            post(given::give_item),
        )
        .route(
            "/api/v1/designs/{design}/characters/{entity}/items/{item}",
            delete(given::take_back_item),
        )
        .route(
            "/api/v1/designs/{design}/characters/{entity}/start",
            axum::routing::put(characters::set_start),
        )
        .route(
            "/api/v1/designs/{design}/characters/{entity}/abilities",
            post(given::teach),
        )
        .route(
            "/api/v1/designs/{design}/characters/{entity}/abilities/{ability}",
            delete(given::take_away),
        )
        .route("/api/v1/designs/{design}/drafts", post(characters::create))
        .route(
            "/api/v1/designs/{design}/seats",
            post(characters::open_seat),
        )
        .route("/api/v1/designs/{design}/kinds", get(designs::kinds))
        .route("/api/v1/designs/{design}/gives", get(designs::gives))
        .route("/api/v1/designs/{design}/blocks", get(designs::blocks))
        .route("/api/v1/designs/{design}/graph", get(graph::design_graph))
        .route(
            "/api/v1/designs/{design}/findings",
            get(graph::design_findings),
        )
        .route("/api/v1/designs/{design}/states", get(graph::design_states))
        .route(
            "/api/v1/designs/{design}/graph/block",
            get(graph::design_block),
        )
        .route(
            "/api/v1/designs/{design}/kinds/{kind}",
            get(designs::kind_entries),
        )
        .route(
            "/api/v1/designs/{design}/kinds/{kind}/entries/{key}",
            get(designs::entry),
        )
        .route(
            "/api/v1/designs/{design}/game/{kind}",
            get(designs::game_blocks),
        )
        .route(
            "/api/v1/designs/{design}/game/{kind}/{name}",
            get(designs::game_block),
        )
        .route(
            "/api/v1/designs/{design}/kinds/{kind}/entries/{key}/card",
            get(designs::card),
        )
        .route(
            "/api/v1/designs/{design}/kinds/{kind}/entries/{key}/sheet",
            get(designs::entry_sheet),
        )
        .route(
            "/api/v1/designs/{design}/kinds/{kind}/entries/{key}/sheet/{page}",
            get(designs::entry_sheet_page),
        )
        .route(
            "/api/v1/designs/{design}/kinds/{kind}/entries/{key}/explain/{attribute}",
            get(designs::explain),
        )
        .route(
            "/api/v1/designs/{design}/versions",
            get(designs::list_versions),
        )
        .route(
            "/api/v1/designs/{design}/versions/{revision}/name",
            axum::routing::put(designs::name_version),
        )
        .route(
            "/api/v1/designs/{design}/versions/{revision}",
            get(designs::read_version),
        )
        .route(
            "/api/v1/designs/{design}/versions/{revision}/restore",
            post(designs::restore_version),
        )
}

/// Worlds, and how each is kept: its chapters, its archive and where it posts.
fn world_routes() -> Routes {
    Router::new()
        .route(
            "/api/v1/worlds/{world}/telemetry",
            post(telemetry::measured_in_world).layer(DefaultBodyLimit::max(telemetry::MAX_BODY)),
        )
        .route(
            "/api/v1/worlds/{world}/download",
            get(archive_worlds::download_world),
        )
        .route(
            "/api/v1/archives",
            post(archives::import).layer(DefaultBodyLimit::max(archives::MAX_ARCHIVE)),
        )
        .route(
            "/api/v1/archives/look",
            post(archives::look).layer(DefaultBodyLimit::max(archives::MAX_ARCHIVE)),
        )
        .route("/api/v1/worlds", get(list_worlds).post(create_world))
        .route(
            "/api/v1/worlds/{world}",
            get(summary).delete(remove_world).put(rename_world),
        )
        .route("/api/v1/worlds/{world}/restart", post(restart))
        .route(
            "/api/v1/worlds/{world}/layout",
            get(layout::read_layout).put(layout::keep_layout),
        )
        .route(
            "/api/v1/worlds/{world}/next-session",
            put(set_next_session).delete(remove_next_session),
        )
        .route("/api/v1/worlds/{world}/discord", get(discord::read_discord))
        .route(
            "/api/v1/worlds/{world}/discord/{channel}",
            put(discord::link_discord).delete(discord::unlink_discord),
        )
        .route("/api/v1/worlds/{world}/chapters", post(start_scenario))
        .route("/api/v1/worlds/{world}/scenarios", get(scenarios))
        .route(
            "/api/v1/worlds/{world}/chapters/check",
            post(check_scenario),
        )
        .route(
            "/api/v1/worlds/{world}/chapters/current/begin",
            post(run_event),
        )
        .route(
            "/api/v1/worlds/{world}/session",
            get(sessions::session).post(sessions::change_session),
        )
}

/// Who is in a world: members, seats, offers, and what the table agreed.
fn people_routes() -> Routes {
    Router::new()
        .route(
            "/api/v1/worlds/{world}/seats/{seat}/edit",
            post(edits::edit_seat),
        )
        .route(
            "/api/v1/worlds/{world}/seats/{seat}/own-dice",
            axum::routing::put(members::set_own_dice),
        )
        .route(
            "/api/v1/worlds/{world}/seats/{seat}/advance",
            post(levels::gain_on_seat),
        )
        .route(
            "/api/v1/worlds/{world}/seats/{seat}/levels/{level}/edit",
            post(levels::revise_on_seat),
        )
        .route(
            "/api/v1/worlds/{world}/seats/{seat}/levels/take-back",
            post(levels::take_back_on_seat),
        )
        .route(
            "/api/v1/worlds/{world}/edit-requests",
            get(edits::edit_requests),
        )
        .route(
            "/api/v1/worlds/{world}/edit-requests/{request}",
            get(edits::edit_request).delete(edits::take_back_request),
        )
        .route(
            "/api/v1/worlds/{world}/edit-requests/{request}/apply",
            post(edits::apply_request),
        )
        .route(
            "/api/v1/worlds/{world}/edit-requests/{request}/send-back",
            post(edits::send_back_request),
        )
        .route("/api/v1/worlds/{world}/safety", get(safety::read_safety))
        .route("/api/v1/worlds/{world}/safety/age", put(safety::set_age))
        .route(
            "/api/v1/worlds/{world}/agreements",
            get(agreements::read_agreements).post(agreements::add_agreement),
        )
        .route(
            "/api/v1/worlds/{world}/agreements/{agreement}",
            delete(agreements::retire_agreement),
        )
        .route(
            "/api/v1/worlds/{world}/agreements/{agreement}/statement",
            post(agreements::statement),
        )
        .route(
            "/api/v1/worlds/{world}/agreements/{agreement}/signatures",
            post(agreements::sign),
        )
        .route(
            "/api/v1/worlds/{world}/safety/items",
            post(safety::add_item),
        )
        .route(
            "/api/v1/worlds/{world}/safety/items/{item}",
            delete(safety::remove_item),
        )
        .route(
            "/api/v1/worlds/{world}/safety/signals",
            post(safety::signal).delete(safety::seen_signals),
        )
        .route("/api/v1/worlds/{world}/tokens", post(reset_tokens))
        .route("/api/v1/worlds/{world}/join", post(join))
        .route("/api/v1/join", post(join_by_code))
        .route("/api/v1/join/check", post(check_invitation))
        .route("/api/v1/worlds/{world}/invites", get(invites).post(invite))
        .route(
            "/api/v1/worlds/{world}/invites/{invite}",
            delete(remove_invite),
        )
        .route("/api/v1/worlds/{world}/members", get(members))
        .route(
            "/api/v1/worlds/{world}/members/{user}",
            delete(remove_member),
        )
        .route(
            "/api/v1/worlds/{world}/attendance",
            get(sessions::attendance),
        )
        .route("/api/v1/worlds/{world}/seats", get(seats))
        .route(
            "/api/v1/worlds/{world}/seats/{seat}",
            post(claim_seat).delete(free_seat),
        )
        .route(
            "/api/v1/worlds/{world}/seats/{seat}/take-back",
            get(check_take_back).post(take_back),
        )
        .route("/api/v1/worlds/{world}/offers", get(offers))
        .route(
            "/api/v1/worlds/{world}/offers/{offer}",
            get(one_offer).delete(refuse_offer),
        )
        .route(
            "/api/v1/worlds/{world}/offers/{offer}/send-back",
            post(send_back_offer),
        )
        .route(
            "/api/v1/worlds/{world}/offers/{offer}/sheet/{page}",
            get(offer_sheet),
        )
        .route(
            "/api/v1/worlds/{world}/offers/{offer}/accept",
            post(accept_offer),
        )
}

/// Playing: actions, asks, time, turns, dice and the Timeline.
fn play_routes() -> Routes {
    Router::new()
        .route("/api/v1/worlds/{world}/actions", get(actions).post(submit))
        .route("/api/v1/worlds/{world}/actions/choices", post(choosing))
        .route(
            "/api/v1/worlds/{world}/prompt",
            get(prompt).post(answer).delete(cancel_prompt),
        )
        .route("/api/v1/worlds/{world}/log", get(log))
        .route("/api/v1/worlds/{world}/time", get(time).post(answer_time))
        .route("/api/v1/worlds/{world}/undo", post(undo).get(undoable))
        .route(
            "/api/v1/worlds/{world}/rolls/{entry}/decide",
            post(decide_roll).get(deciding),
        )
        .route(
            "/api/v1/worlds/{world}/commands",
            get(commands).post(command),
        )
        .route("/api/v1/worlds/{world}/asks", get(open_asks).post(ask))
        .route("/api/v1/worlds/{world}/asks/choices", post(secret_choices))
        .route("/api/v1/worlds/{world}/asks/gm", post(ask_for))
        .route("/api/v1/worlds/{world}/asks/lately", get(asked_lately))
        .route(
            "/api/v1/worlds/{world}/asks/requests",
            get(ask_requests).post(request_ask),
        )
        .route(
            "/api/v1/worlds/{world}/asks/requests/{request}/approve",
            post(approve_ask_request),
        )
        .route(
            "/api/v1/worlds/{world}/asks/requests/{request}/refuse",
            post(refuse_ask_request),
        )
        .route("/api/v1/worlds/{world}/decks", get(decks))
        .route("/api/v1/worlds/{world}/asks/{ask}", delete(withdraw_ask))
        .route("/api/v1/worlds/{world}/asks/{ask}/answer", post(answer_ask))
        .route(
            "/api/v1/worlds/{world}/asks/{ask}/choices",
            post(ask_choices),
        )
        .route("/api/v1/worlds/{world}/timeline", get(timeline))
        .route(
            "/api/v1/worlds/{world}/timeline/{entry}/chances",
            get(chances::roll_chances),
        )
        .route("/api/v1/worlds/{world}/dice", get(chances::world_dice))
        .route(
            "/api/v1/worlds/{world}/chances",
            get(chances::world_chances),
        )
        .route("/api/v1/worlds/{world}/turn", post(turn).get(turn_help))
        .route(
            "/api/v1/worlds/{world}/encounters/current",
            post(encounter).get(taking_part),
        )
        .route("/api/v1/worlds/{world}/encounters", get(prepared))
        .route(
            "/api/v1/worlds/{world}/encounters/{encounter}/treasure",
            post(treasure),
        )
        .route("/api/v1/worlds/{world}/endings", get(endings))
        .route("/api/v1/worlds/{world}/end", post(end))
        .route("/api/v1/worlds/{world}/tables", get(tables::tables))
        .route(
            "/api/v1/worlds/{world}/tables/{table}/roll",
            post(tables::roll_table),
        )
        .route("/api/v1/worlds/{world}/events", get(events))
}

/// What is in a world, and changes the GM makes to it.
fn thing_routes() -> Routes {
    Router::new()
        .route("/api/v1/worlds/{world}/views", get(views))
        .route("/api/v1/worlds/{world}/views/{view}", get(view))
        .route("/api/v1/worlds/{world}/entities", get(entities))
        .route("/api/v1/worlds/{world}/catalogue", get(catalogue))
        .route(
            "/api/v1/worlds/{world}/definitions/{definition}/card",
            get(records::definition_card),
        )
        .route("/api/v1/worlds/{world}/entities/{entity}", get(entity))
        .route("/api/v1/worlds/{world}/entities/{entity}/gives", get(gives))
        .route(
            "/api/v1/worlds/{world}/entities/{entity}/explain/{attribute}",
            get(explain),
        )
        .route(
            "/api/v1/worlds/{world}/entities/{entity}/explain/{attribute}/history",
            get(history),
        )
        .route(
            "/api/v1/worlds/{world}/entities/{entity}/attributes/{attribute}",
            axum::routing::put(sheets::write),
        )
        .route(
            "/api/v1/worlds/{world}/entities/{entity}/name",
            axum::routing::put(sheets::rename),
        )
        .route(
            "/api/v1/worlds/{world}/entities/{entity}/sheet/{sheet}",
            get(sheets::first_page),
        )
        .route(
            "/api/v1/worlds/{world}/entities/{entity}/sheet/{sheet}/{page}",
            get(sheets::page),
        )
        .route(
            "/api/v1/worlds/{world}/entities/{entity}/sheet/{sheet}/explain/{*path}",
            get(sheets::explain),
        )
        .route("/api/v1/worlds/{world}/forms/{place}", get(sheets::forms))
        .route("/api/v1/worlds/{world}/edits", post(edit))
}

/// A world's maps, and its pictures and sounds.
fn map_routes() -> Routes {
    Router::new()
        .route(
            "/api/v1/worlds/{world}/layers",
            get(layers).put(change_layers),
        )
        .route("/api/v1/worlds/{world}/layers/check", post(check_layers))
        .route("/api/v1/worlds/{world}/maps", get(list_maps))
        .route("/api/v1/worlds/{world}/maps/{map}", get(read_map))
        .route("/api/v1/worlds/{world}/maps/{map}/overlay", get(overlay))
        .route("/api/v1/worlds/{world}/maps/{map}/hcl", get(map_hcl))
        .route("/api/v1/worlds/{world}/maps/{map}/reach", get(reach_map))
        .route("/api/v1/worlds/{world}/maps/{map}/measure", get(measure))
        .route("/api/v1/worlds/{world}/maps/{map}/choices", get(choices))
        .route("/api/v1/worlds/{world}/maps/{map}/pings", post(ping))
        .route(
            "/api/v1/worlds/{world}/maps/{map}/sites/{site}/enter",
            post(maps::enter_site),
        )
        .route(
            "/api/v1/worlds/{world}/maps/{map}/leave",
            post(maps::leave_map),
        )
        .route(
            "/api/v1/worlds/{world}/maps/{map}/free-move",
            post(free_move),
        )
        .route(
            "/api/v1/worlds/{world}/maps/{map}/triggers",
            get(triggers_on_map),
        )
        .route(
            "/api/v1/worlds/{world}/assets",
            get(assets::world_assets)
                .post(add_asset)
                .layer(DefaultBodyLimit::max(MAX_SOUND + 1)),
        )
        .route(
            "/api/v1/worlds/{world}/assets/from",
            post(assets::from_library),
        )
        .route(
            "/api/v1/worlds/{world}/assets/{asset}",
            get(asset)
                .patch(assets::name_world_asset)
                .delete(assets::remove_world_asset),
        )
        .route(
            "/api/v1/worlds/{world}/portrait",
            post(assets::set_portrait),
        )
        .route(
            "/api/v1/worlds/{world}/sound",
            get(sound::sound).delete(sound::stop_all_sound),
        )
        .route(
            "/api/v1/worlds/{world}/sound/listening",
            post(sound::listening),
        )
        .route(
            "/api/v1/worlds/{world}/sound/{channel}",
            put(sound::play_sound).delete(sound::stop_sound),
        )
        .route(
            "/api/v1/worlds/{world}/maps/{map}/layers/{layer}/tiles/{tile}",
            get(tile),
        )
        .route(
            "/api/v1/worlds/{world}/maps/{map}/drawings",
            post(add_drawing),
        )
        .route(
            "/api/v1/worlds/{world}/maps/{map}/drawings/{drawing}",
            delete(remove_drawing),
        )
        .route("/api/v1/worlds/{world}/reminders", get(reminders))
        .route(
            "/api/v1/worlds/{world}/reminders/{reminder}",
            post(reminder),
        )
        .route("/api/v1/worlds/{world}/maps/{map}/area", post(area))
        .route("/api/v1/worlds/{world}/nearby", get(nearby))
        .route("/api/v1/worlds/{world}/look/{entity}", get(look))
}

async fn no_such_path() -> ApiError {
    ApiError::not_found("there is nothing at this path; the API is under /api/v1 (see docs/API.md)")
}

async fn method_not_allowed() -> ApiError {
    ApiError::new(
        StatusCode::METHOD_NOT_ALLOWED,
        "this path does not take that method (see docs/API.md)",
    )
}

/// Which API this server speaks, and which build of Charming it is. Needs
/// no token, so a client can check it can talk to the server first.
async fn version() -> Json<VersionInfo> {
    Json(VersionInfo::this())
}
