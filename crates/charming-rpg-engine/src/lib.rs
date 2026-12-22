//! The game engine: the in-memory game world, the tick loop, recalculation,
//! Watchers, the Timeline, and the in-process API used by concrete UIs
//! (see Worlds in docs/engine/worlds.md, Engine and API).
//!
//! Storage and the clock are reached through traits, so the engine does not
//! depend on SQLite and tests can fix the time.

mod actor;
pub mod budget;
pub mod chances;
mod commanders;
pub mod draft;
pub mod edit;
mod entries;
mod entry_text;
pub mod eval;
pub mod explain;
mod game;
mod map_view;
pub mod maps;
pub mod previews;
pub mod reading;
pub mod reads;
mod rng;
pub mod sheet;
pub mod sight;
pub mod storage;
mod summary;
mod throw;
pub mod timeline;
mod trace;
mod view;
pub mod words;
pub mod world;
pub mod written;
mod zones;

pub use game::{
    AbilityView, ActionCost, ActionOption, AskFor, AskOffer, AskRequestModel, AskRequestOffer,
    AskedLately, BROKEN_FOR_PLAYERS, CardShown, ChapterReport, CharacterFit, CharacterReach,
    Choosing, CommandOffer, DecidableGrade, DeckOffer, EncounterOffer, EndingNamed, EndingOffer,
    EventOffer, Fullness, Game, GameError, GrantView, HALTED_FOR_PLAYERS, HeldView, InputOption,
    KindOffer, MAX_LATELY, MAX_LONG_TIME, MAX_REASON, MAX_RULES_TURNS, MAX_TIME_AT_ONCE,
    ModifierOption, NewDefinition, NewField, NewOffer, NextInput, OpenAskModel, Outcome, OwnOffer,
    PASS_LIMIT, PageCounts, ParamKind, ParamOffer, Passing, PlaceOffer, PreparedCreature,
    PreparedEncounter, PreparedStart, QuestionOffer, RandomTable, ReadyOffer, RecipeOffer,
    RefusedTurn, ReturnedCharacter, RewardOffer, RewardOffers, RowEncounter, RulesTurn,
    SURE_TIME_LIMIT, SeenBy, SessionAnswer, SessionPlayer, SessionQuestion, StandIn, Tier,
    TimeCheck, ToOffer, TogetherCount, TriggerOffers, TurnHelp, Undoable, WantedInput, Weighed,
    Worth, gm_mode, recipe_offers_in, words_match, worth_label,
};
pub use map_view::{
    AreaModel, At, BarrierModel, ChosenDoes, ChosenWho, GridModel, LayerModel, LayerPicture,
    MapListing, MapModel, MapToken, MarkModel, Measured, OverlayModel, PanelToken, Place,
    ReachCell, ReachModel, RegionModel, Seen, TerrainModel, TokenBadge, TokenBar, TrayItem,
    TriggerChosen, TriggerKind, TriggerModel, WallModel, ZoneTriggerModel, reach_model,
};
pub use reading::Reading;
pub use summary::{
    FreeMoveSummary, GameTime, NumberedName, PromptSummary, Summary, TimeRequestSummary,
    TurnBudget, TurnLeft, TurnPlace, TurnSummary,
};
pub use view::{
    AttributeRow, NamedList, PanelModel, StatusChoice, StatusRow, UseRow, ViewError, ViewModel,
    Viewer,
};
