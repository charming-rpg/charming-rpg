//! The engine's built-in functions, each with its name and how many
//! arguments it takes, in one table, so the loader, the checker and the
//! engine know the same ones and agree on them. The engine matches on
//! `Builtin` with no catch-all, so one it cannot work out does not build.

/// Each row: the variant, its name, the least and the most arguments it
/// takes (`None` for any number), what they are, for the message when
/// there are too few or too many, and `pure` if it reads nothing of the
/// world, so a preview can run it.
macro_rules! builtins {
    ($($variant:ident = $name:literal, $least:literal, $most:expr $(, $what:literal)? $(=> $pure:ident)?;)*) => {
        /// A function the engine provides.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Builtin {
            $($variant,)*
        }

        impl Builtin {
            /// Every name, in the order of the table.
            pub const NAMES: &'static [&'static str] = &[$($name,)*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Builtin::$variant => $name,)*
                }
            }

            /// The built-in function with this name, if there is one.
            pub fn named(name: &str) -> Option<Builtin> {
                match name {
                    $($name => Some(Builtin::$variant),)*
                    _ => None,
                }
            }

            /// The least and the most arguments it takes, `None` for any
            /// number.
            pub fn arguments(self) -> (usize, Option<usize>) {
                match self {
                    $(Builtin::$variant => ($least, $most),)*
                }
            }

            /// Whether it reads nothing of the world, only its arguments.
            pub fn is_pure(self) -> bool {
                match self {
                    $(Builtin::$variant => false $(|| stringify!($pure) == "pure")?,)*
                }
            }

            /// What its arguments are, if the table says.
            fn what(self) -> Option<&'static str> {
                match self {
                    $(Builtin::$variant => None::<&'static str>$(.or(Some($what)))?,)*
                }
            }
        }
    };
}

builtins! {
    Contents = "contents", 1, Some(1);
    IsA = "is_a", 2, Some(2);
    Used = "used", 2, Some(2), "an entity, and the name of its container in quotes";
    CapacityOf = "capacity_of", 2, Some(2), "an entity, and the name of its container in quotes";
    Over = "over", 2, Some(2), "an entity, and the name of its container in quotes";
    HasStatus = "has_status", 2, Some(3), "an entity, a status, and what it came from";
    ImmuneTo = "immune_to", 2, Some(2), "an entity, and a status";
    Statuses = "statuses", 1, Some(2), "an entity, and a status";
    HasAnyStatus = "has_any_status", 2, Some(2), "an entity, and a list of statuses";
    StatusesFrom = "statuses_from", 2, Some(2), "a source, and a status";
    Sustaining = "sustaining", 1, Some(2), "an entity, and a sustain";
    PlayedBy = "played_by", 1, Some(1);
    Seated = "seated", 0, Some(0);
    PreviousEnding = "previous_ending", 0, Some(0);
    LastEncounterLabel = "last_encounter_label", 0, Some(0);
    LastEncounterWorth = "last_encounter_worth", 0, Some(0);
    Present = "present", 0, Some(0);
    SessionsPlayed = "sessions_played", 1, Some(1), "a character";
    CommandedBy = "commanded_by", 1, Some(1);
    Commanding = "commanding", 1, Some(1);
    SeatPlaying = "seat_playing", 1, Some(1);
    Underlying = "underlying", 1, Some(1);
    TimeText = "time_text", 1, Some(1), "a number of the game's smallest unit of time";
    Contains = "contains", 2, Some(2) => pure;
    Compact = "compact", 1, Some(1) => pure;
    Concat = "concat", 0, None => pure;
    Slice = "slice", 3, Some(3);
    Insert = "insert", 3, Some(3);
    Range = "range", 2, Some(2);
    IndexOf = "index_of", 2, Some(2);
    Length = "length", 1, Some(1) => pure;
    Min = "min", 0, None => pure;
    Max = "max", 0, None => pure;
    Sum = "sum", 1, Some(1);
    Any = "any", 1, Some(2), "a list of conditions, or a list and a condition read for each, as `each`";
    All = "all", 1, Some(2), "a list of conditions, or a list and a condition read for each, as `each`";
    Count = "count", 1, Some(2), "a list of conditions, or a list and a condition read for each, as `each`";
    Filter = "filter", 2, Some(2), "a list, and a condition read for each, as `each`";
    Union = "union", 2, Some(2), "two lists" => pure;
    Without = "without", 2, Some(2), "a list, and the list of what to leave out" => pure;
    Flatten = "flatten", 1, Some(1), "a list of lists" => pure;
    Try = "try", 2, Some(2) => pure;
    Base = "base", 1, Some(1) => pure;
    Default = "default", 2, Some(2) => pure;
    Switch = "switch", 2, Some(3), "a value, its cases, and what it gives for any other";
    Clamp = "clamp", 3, Some(3), "a number, the least it may be, and the most";
    First = "first", 1, Some(1);
    SortBy = "sort_by", 2, Some(2), "a list, and what to order it by, reading `each`";
    MinBy = "min_by", 2, Some(2), "a list, and what to find the least of, reading `each`";
    MaxBy = "max_by", 2, Some(2), "a list, and what to find the most of, reading `each`";
    HasAbility = "has_ability", 2, Some(2), "an entity, and an ability's definition";
    IsReady = "is_ready", 2, Some(2), "an entity, and an ability's definition";
    Dice = "dice", 2, Some(2), "how many dice, and their sides";
    Threshold = "threshold", 3, None, "a value, what it gives below the first step, and the steps";
    Join = "join", 2, Some(2) => pure;
    Lower = "lower", 1, Some(1) => pure;
    ToNumber = "to_number", 1, Some(1);
    RollTagNamed = "roll_tag_named", 1, Some(1);
    Upper = "upper", 1, Some(1) => pure;
    ForGm = "for_gm", 1, Some(1), "the words only the GM reads, written as `${for_gm(\"...\")}` in a message";
    Floor = "floor", 1, Some(1) => pure;
    Ceil = "ceil", 1, Some(1) => pure;
    Round = "round", 1, Some(1) => pure;
    Point = "point", 2, Some(2) => pure;
    Circle = "circle", 2, Some(2) => pure;
    Ring = "ring", 3, Some(3) => pure;
    RingLine = "ring_line", 2, Some(2);
    Square = "square", 2, Some(2) => pure;
    Line = "line", 3, Some(3) => pure;
    Cone = "cone", 4, Some(4) => pure;
    Along = "along", 2, Some(2);
    Distance = "distance", 2, Some(2) => pure;
    Adjacent = "adjacent", 2, Some(2) => pure;
    InRange = "in_range", 3, Some(3) => pure;
    Direction = "direction", 2, Some(2) => pure;
    TerrainAt = "terrain_at", 1, Some(1) => pure;
    RegionsAt = "regions_at", 1, Some(1) => pure;
    LineClear = "line_clear", 2, Some(2) => pure;
    Route = "route", 2, Some(2);
    AwayFrom = "away_from", 3, Some(3);
    Towards = "towards", 3, Some(3);
    RouteAway = "route_away", 3, Some(3);
    Inside = "inside", 2, Some(2);
    CanSee = "can_see", 2, Some(3) => pure;
    Perceives = "perceives", 2, Some(3);
    LightAt = "light_at", 1, Some(1);
    Definitions = "definitions", 1, Some(1), "an entity type, e.g. `entity_type.cantrip`";
    Abilities = "abilities", 1, Some(2), "an entity, and an Ability Kind";
    ReadyAbilities = "ready_abilities", 1, Some(2), "an entity, and an Ability Kind";
    UsesLeft = "uses_left", 1, Some(1);
    Holder = "holder", 1, Some(1);
    AbilitySource = "ability_source", 1, Some(1);
    Lookup = "lookup", 2, Some(2);
    InEncounter = "in_encounter", 1, Some(1);
    HasTurn = "has_turn", 1, Some(1);
}

impl Builtin {
    /// Why `given` arguments will not do, e.g. "`point` takes 2 arguments",
    /// or nothing if they will.
    pub fn wrong_count(self, given: usize) -> Option<String> {
        let (least, most) = self.arguments();
        if given >= least && most.is_none_or(|m| given <= m) {
            return None;
        }
        let name = self.name();
        let takes = match most {
            Some(m) if m == least => {
                format!("{least} argument{}", if least == 1 { "" } else { "s" })
            }
            Some(m) if m == least + 1 => format!("{least} or {m} arguments"),
            Some(m) => format!("from {least} to {m} arguments"),
            None => format!(
                "at least {least} argument{}",
                if least == 1 { "" } else { "s" }
            ),
        };
        Some(match self.what() {
            Some(what) => format!("`{name}` takes {takes}: {what}"),
            None => format!("`{name}` takes {takes}"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_is_its_own() {
        for name in Builtin::NAMES {
            let b = Builtin::named(name);
            assert_eq!(b.map(Builtin::name), Some(*name));
        }
        assert_eq!(Builtin::named("nothing"), None);
    }

    #[test]
    fn what_reads_the_world_is_not_pure() {
        assert!(Builtin::Floor.is_pure());
        assert!(Builtin::Point.is_pure());
        assert!(!Builtin::Contents.is_pure());
        assert!(!Builtin::HasStatus.is_pure());
        assert_eq!(
            Builtin::NAMES
                .iter()
                .filter(|n| Builtin::named(n).is_some_and(Builtin::is_pure))
                .count(),
            32
        );
    }

    #[test]
    fn too_few_or_too_many_arguments_say_how_many() {
        assert_eq!(Builtin::Point.wrong_count(2), None);
        assert_eq!(
            Builtin::Point.wrong_count(1).as_deref(),
            Some("`point` takes 2 arguments")
        );
        assert_eq!(
            Builtin::Length.wrong_count(0).as_deref(),
            Some("`length` takes 1 argument")
        );
        assert_eq!(
            Builtin::HasStatus.wrong_count(4).as_deref(),
            Some("`has_status` takes 2 or 3 arguments: an entity, a status, and what it came from")
        );
        assert_eq!(Builtin::Min.wrong_count(0), None);
        assert_eq!(Builtin::Concat.wrong_count(9), None);
    }
}
