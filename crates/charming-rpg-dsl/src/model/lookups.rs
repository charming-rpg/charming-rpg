//! Finding a block of a game definition by name, and what an entity type
//! inherits (see Names in DSL.md).

use super::*;

/// Finding a block by its name, among those of its kind, in the order they
/// are written.
macro_rules! by_names {
    ($($find:ident, $field:ident, $ty:ty;)*) => {
        impl GameDefinition {
            $(
                pub fn $find(&self, name: &str) -> Option<&$ty> {
                    self.$field.iter().find(|x| x.name == name)
                }
            )*
        }
    };
}

by_names! {
    table, tables, TableDef;
    command, commands, CommandDef;
    ask, asks, AskDef;
    ready, ready, ReadyDef;
    recovery, recoveries, RecoveryDef;
    outcome, outcomes, OutcomeDef;
    clock, clocks, ClockDef;
    encounter, encounters, EncounterDef;
    ending, endings, EndingDef;
    session_question, session_questions, SessionQuestionDef;
    die, dice, DieDef;
    roll_tag, roll_tags, NameDef;
    sustain, sustains, SustainDef;
    stacking, stackings, StackingDef;
    group, groups, NameDef;
    roll_flag, roll_flags, NameDef;
    panel, panels, PanelDef;
    view, views, ViewDef;
    sheet, sheets, SheetDef;
    theme, themes, ThemeDef;
}

impl GameDefinition {
    pub fn entity_type(&self, name: &str) -> Option<&EntityTypeDef> {
        by_name(&self.entity_types, &self.names().entity_types, name, |t| {
            t.name.as_str()
        })
    }

    /// The type and its ancestors, nearest first. Each type's is worked out
    /// once, with the index of names, as reading an attribute asks for it.
    pub fn type_chain(&self, name: &str) -> Vec<&EntityTypeDef> {
        let index = self.names();
        let (count, places) = &index.entity_types;
        let type_at = |i: &usize| self.entity_types.get(*i);
        if *count == self.entity_types.len() {
            return match places.get(name).and_then(|i| index.chains.get(*i)) {
                Some(chain) => chain.iter().filter_map(type_at).collect(),
                None => Vec::new(),
            };
        }
        // The list has changed since: work it out from the list itself
        let fresh = places_of(&self.entity_types);
        fresh.get(name).map_or_else(Vec::new, |&i| {
            chain_from(&self.entity_types, &fresh, i)
                .iter()
                .filter_map(type_at)
                .collect()
        })
    }

    /// What `pick` finds first on a type's chain, nearest first.
    fn nearest<'a, T>(
        &'a self,
        name: &str,
        pick: impl Fn(&'a EntityTypeDef) -> Option<&'a T>,
    ) -> Option<&'a T> {
        self.type_chain(name).into_iter().find_map(pick)
    }

    /// A type's name as said to people: the nearest `label` on its chain,
    /// else its key spoken.
    pub fn type_label(&self, name: &str) -> String {
        self.type_label_said(name)
            .map_or_else(|| spoken(name), str::to_string)
    }

    /// A type's `label` where it or a type it extends says one.
    pub fn type_label_said(&self, name: &str) -> Option<&str> {
        self.nearest(name, |t| t.label.as_ref()).map(String::as_str)
    }

    /// A type's one line: the nearest `short` on its chain.
    pub fn type_short(&self, name: &str) -> Option<&str> {
        self.nearest(name, |t| t.short.as_ref()).map(String::as_str)
    }

    /// A type's longer help: the nearest `help` on its chain.
    pub fn type_help(&self, name: &str) -> Option<&str> {
        self.nearest(name, |t| t.help.as_ref()).map(String::as_str)
    }

    /// Whether entities of this type are maps.
    pub fn is_map(&self, name: &str) -> bool {
        self.type_chain(name).iter().any(|t| t.is_map)
    }

    /// Whether entities of a type are what the party holds together, by it
    /// or a type it extends.
    pub fn is_party_store(&self, name: &str) -> bool {
        self.type_chain(name).iter().any(|t| t.party_store)
    }

    /// How entities of a type stand on a map: the nearest `token` on its
    /// chain.
    pub fn barrier_of(&self, name: &str) -> Option<&BarrierDef> {
        self.nearest(name, |t| t.barrier.as_ref())
    }

    /// What a type's entities are immune to: every `immune_to` on its
    /// chain, nearest first.
    pub fn immune_to_of(&self, name: &str) -> Vec<&Expr> {
        self.type_chain(name)
            .iter()
            .filter_map(|t| t.immune_to.as_ref())
            .collect()
    }

    /// Who gives a type's entities their orders: the nearest `commanded_by`
    /// on its chain.
    pub fn commanded_by_of(&self, name: &str) -> Option<&Expr> {
        self.nearest(name, |t| t.commanded_by.as_ref())
    }

    /// Whether a type's entities go with whoever commands them: any type on
    /// its chain says `companion`.
    pub fn is_companion(&self, name: &str) -> bool {
        self.type_chain(name).iter().any(|t| t.companion)
    }

    /// The attribute which names who commands a companion type's entities:
    /// its nearest `commanded_by`, if that is `self.OWNER`, an attribute of
    /// its own, which a companion made for a character is given.
    pub fn companion_attribute(&self, name: &str) -> Option<&str> {
        let by = self.commanded_by_of(name)?;
        match by.path() {
            Some(("self", rest)) if rest.len() == 1 => Some(rest[0]),
            _ => None,
        }
    }

    /// Whether a type's entities can act now: the nearest `acts` on its chain.
    pub fn acts_of(&self, name: &str) -> Option<&Expr> {
        self.nearest(name, |t| t.acts.as_ref())
    }

    /// The zone entities of a type bear: the nearest on its chain.
    pub fn zone_of(&self, name: &str) -> Option<&ZoneDef> {
        self.nearest(name, |t| t.zone.as_ref())
    }

    pub fn token_of(&self, name: &str) -> Option<&TokenDef> {
        self.nearest(name, |t| t.token.as_ref())
    }

    /// The game system's senses. One with none has `sight`, which needs
    /// light.
    pub fn senses(&self) -> Vec<SenseDef> {
        match &self.system.space {
            Some(space) if !space.senses.is_empty() => space.senses.clone(),
            _ => vec![SenseDef {
                name: DEFAULT_SENSE.into(),
                label: "Sight".into(),
                light: true,
                span: None,
            }],
        }
    }

    /// The cost of each diagonal step along a line, repeating.
    pub fn diagonals(&self) -> &[u64] {
        match &self.system.space {
            Some(space) => &space.diagonals,
            None => &[1],
        }
    }
}

impl GameDefinition {
    /// Whether `name` is `ancestor` or extends it. It walks the chain rather
    /// than collecting it, as listing actions asks this for every ability of
    /// every action; no chain is longer than there are types, which also
    /// stops a loop of `extends`.
    pub fn is_a(&self, name: &str, ancestor: &str) -> bool {
        let index = self.names();
        let (count, places) = &index.entity_types;
        if *count == self.entity_types.len() {
            // The type's chain is worked out already, with the index
            return match places.get(name).and_then(|i| index.chains.get(*i)) {
                Some(chain) => chain
                    .iter()
                    .filter_map(|i| self.entity_types.get(*i))
                    .any(|t| t.name == ancestor),
                None => false,
            };
        }
        let mut current = self.entity_type(name);
        for _ in 0..self.entity_types.len() {
            let Some(t) = current else {
                return false;
            };
            if t.name == ancestor {
                return true;
            }
            current = t.extends.as_deref().and_then(|p| self.entity_type(p));
        }
        false
    }

    /// Whether one of two types is the other or extends it, so a value of
    /// one may be of the other.
    pub fn related(&self, a: &str, b: &str) -> bool {
        self.is_a(a, b) || self.is_a(b, a)
    }

    /// Who can see entities of a type: the nearest `visible` on its chain.
    pub fn visible_of(&self, name: &str) -> Option<&Expr> {
        self.nearest(name, |t| t.visible.as_ref())
    }

    /// Who can see an entity's attributes by default: the nearest
    /// `attributes_visible` on its type's chain.
    pub fn attributes_visible_of(&self, name: &str) -> Option<&Expr> {
        self.nearest(name, |t| t.attributes_visible.as_ref())
    }

    /// All attributes of a type, including inherited ones, ancestors first.
    pub fn attributes_of(&self, name: &str) -> Vec<&AttributeDef> {
        self.type_chain(name)
            .iter()
            .rev()
            .flat_map(|t| t.attributes.iter())
            .collect()
    }

    /// What a GM sets on one of a type as it is made by hand, e.g. a door
    /// with the map's Doors tool, and what is written back of it: each
    /// attribute with a `label`, not `hidden`, not its player's to write,
    /// of one value, true or false, a number, text, one of a list, or an
    /// entity, or a list or set of entities (see Doors are entities in
    /// docs/engine/maps.md).
    pub fn settable_attributes(&self, name: &str) -> Vec<&AttributeDef> {
        self.attributes_of(name)
            .into_iter()
            .filter(|a| a.label.is_some() && !a.hidden && !a.written_by_player)
            .filter(|a| {
                matches!(
                    a.ty,
                    AttrType::Bool
                        | AttrType::Number
                        | AttrType::String
                        | AttrType::Enum(_)
                        | AttrType::Entity(_)
                ) || matches!(&a.ty, AttrType::List(of) | AttrType::Set(of) if matches!(**of, AttrType::Entity(_)))
            })
            .collect()
    }

    pub fn derived_of(&self, name: &str) -> Vec<&DerivedDef> {
        self.type_chain(name)
            .iter()
            .rev()
            .flat_map(|t| t.derived.iter())
            .collect()
    }

    /// A slot or container's name as the game says it: its `label`, or its
    /// key spoken, `main_hand` as "Main hand", where it has none or the
    /// type has no such holder.
    pub fn holder_label(&self, type_name: &str, holder: &str) -> String {
        self.slot_of(type_name, holder)
            .or_else(|| self.container_of(type_name, holder))
            .and_then(|h| h.label.clone())
            .unwrap_or_else(|| spoken(holder))
    }

    /// The same in a sentence, "Ilse's origin casting": the first letter of
    /// a label in lower case, unless the word is written with capitals, as
    /// an acronym is.
    pub fn holder_phrase(&self, type_name: &str, holder: &str) -> String {
        let said = self.holder_label(type_name, holder);
        let first = said.split(' ').next().unwrap_or("");
        if first.chars().skip(1).any(char::is_uppercase) {
            return said;
        }
        let mut chars = said.chars();
        chars
            .next()
            .map_or_else(String::new, |c| c.to_lowercase().chain(chars).collect())
    }

    pub fn slot_of(&self, type_name: &str, slot: &str) -> Option<&HolderDef> {
        self.type_chain(type_name)
            .iter()
            .flat_map(|t| t.slots.iter())
            .find(|s| s.name == slot)
    }

    pub fn container_of(&self, type_name: &str, container: &str) -> Option<&HolderDef> {
        self.type_chain(type_name)
            .iter()
            .flat_map(|t| t.containers.iter())
            .find(|s| s.name == container)
    }

    pub fn attribute(&self, type_name: &str, attr: &str) -> Option<&AttributeDef> {
        // The first of those `attributes_of` lists, ancestors first, without
        // listing them: a read of an attribute asks for this each time
        self.chain_ancestors_first(type_name, |t| t.attributes.iter().find(|a| a.name == attr))
    }

    /// The default of an attribute for one of a type: the nearest default of
    /// a type's own on its chain, e.g. a monster's `SIDE`, else the
    /// attribute's own `default` (see Defaults of a type's own in docs/dsl/entity-types.md).
    /// What reads a default reads it here, with the entity's type, not from
    /// the attribute alone.
    pub fn default_of(&self, type_name: &str, attr: &str) -> Option<&Expr> {
        self.chain_nearest_first(type_name, |t| {
            t.defaults.iter().find(|(n, _)| n == attr).map(|(_, e)| e)
        })
        .or_else(|| self.attribute(type_name, attr)?.default.as_ref())
    }

    pub fn derived(&self, type_name: &str, attr: &str) -> Option<&DerivedDef> {
        self.chain_ancestors_first(type_name, |t| t.derived.iter().find(|d| d.name == attr))
    }

    /// What `find` first finds on the type's chain, the type itself first,
    /// without collecting the chain when its index is current.
    fn chain_nearest_first<'a, T>(
        &'a self,
        name: &str,
        find: impl Fn(&'a EntityTypeDef) -> Option<&'a T>,
    ) -> Option<&'a T> {
        let index = self.names();
        let (count, places) = &index.entity_types;
        if *count == self.entity_types.len() {
            let chain = places.get(name).and_then(|i| index.chains.get(*i))?;
            return chain
                .iter()
                .filter_map(|i| self.entity_types.get(*i))
                .find_map(find);
        }
        self.type_chain(name).into_iter().find_map(find)
    }

    /// What `find` first finds on the type's chain, ancestors first, without
    /// collecting the chain when its index is current.
    fn chain_ancestors_first<'a, T>(
        &'a self,
        name: &str,
        find: impl Fn(&'a EntityTypeDef) -> Option<&'a T>,
    ) -> Option<&'a T> {
        let index = self.names();
        let (count, places) = &index.entity_types;
        if *count == self.entity_types.len() {
            let chain = places.get(name).and_then(|i| index.chains.get(*i))?;
            return chain
                .iter()
                .rev()
                .filter_map(|i| self.entity_types.get(*i))
                .find_map(find);
        }
        self.type_chain(name).into_iter().rev().find_map(find)
    }

    pub fn definition(&self, name: &str) -> Option<&DefinitionDef> {
        by_name(&self.definitions, &self.names().definitions, name, |d| {
            d.name.as_str()
        })
    }
}

impl GameDefinition {
    /// What makes a type an Ability Kind: the nearest `ability` on its chain.
    pub fn ability_of(&self, name: &str) -> Option<&AbilityDef> {
        self.nearest(name, |t| t.ability.as_ref())
    }

    /// The Ability Kind an action's `ability` names, itself or through one
    /// of its definitions.
    pub fn ability_kind_named(&self, name: &str) -> Option<&str> {
        if self.ability_of(name).is_some() {
            return Some(self.entity_type(name)?.name.as_str());
        }
        let def = self.definition(name)?;
        self.ability_of(&def.entity_type)?;
        Some(def.entity_type.as_str())
    }

    /// Whether an instance of `status` is one of `asked`: the same status,
    /// or one it counts as, directly or through another (see `counts_as` in
    /// MVP36.md). `charming-rpg check` refuses a cycle, and the depth is a
    /// guard.
    pub fn status_counts_as(&self, status: &str, asked: &str) -> bool {
        let mut pending = vec![(status, 0usize)];
        while let Some((s, depth)) = pending.pop() {
            if s == asked {
                return true;
            }
            if depth < 16
                && let Some(def) = self.status(s)
            {
                pending.extend(def.counts_as.iter().map(|c| (c.as_str(), depth + 1)));
            }
        }
        false
    }

    /// A declared die's faces, for checking and throwing notation.
    pub fn die_faces(&self, name: &str) -> Option<&[crate::dice::Face]> {
        self.die(name).map(|d| d.faces.as_slice())
    }

    /// A declared die's faces as numbers, a face with none counting 0.
    pub fn die_numbers(&self, name: &str) -> Option<Vec<i64>> {
        self.die_faces(name)
            .map(|faces| faces.iter().map(|f| f.value.unwrap_or(0)).collect())
    }

    pub fn status(&self, name: &str) -> Option<&StatusDef> {
        by_name(&self.statuses, &self.names().statuses, name, |o| {
            o.name.as_str()
        })
    }

    /// The sheet an entity of a type is drawn by: the one whose
    /// `subject_type` is nearest on its chain (see Forms in docs/dsl/sheets.md).
    pub fn sheet_of(&self, entity_type: &str) -> Option<&SheetDef> {
        self.type_chain(entity_type)
            .into_iter()
            .find_map(|t| self.sheets.iter().find(|s| s.subject_type == t.name))
    }

    /// The `sheet` a choice process shows: the one it names, or the one the
    /// view it names shows (see The sheet in character creation in docs/engine/sheets.md).
    pub fn process_sheet(&self, process: &ChoiceProcessDef) -> Option<&SheetDef> {
        self.sheet(&process.sheet).or_else(|| {
            let shown = self.view(&process.sheet)?.sheet.as_deref()?;
            self.sheet(shown)
        })
    }

    pub fn function(&self, name: &str) -> Option<&FunctionDef> {
        by_name(&self.functions, &self.names().functions, name, |f| {
            f.name.as_str()
        })
    }

    pub fn procedure(&self, name: &str) -> Option<&ProcedureDef> {
        by_name(&self.procedures, &self.names().procedures, name, |p| {
            p.name.as_str()
        })
    }

    /// The entity types which could bear what a definition of `ty` gives: those
    /// with a slot, or a container which grants, which holds it, and those which
    /// hold one of those so, and on up, as a grant goes (see Abilities in
    /// DSL.md).
    pub fn bearer_types(&self, ty: &str) -> Vec<String> {
        let game = self;
        let mut held = vec![ty.to_string()];
        let mut out: Vec<String> = Vec::new();
        let mut i = 0;
        while let Some(inner) = held.get(i).cloned() {
            i += 1;
            for t in &game.entity_types {
                let holds = game.type_chain(&t.name).iter().any(|c| {
                    c.slots
                        .iter()
                        .chain(c.containers.iter().filter(|h| h.grants))
                        .any(|h| game.is_a(&inner, &h.holds))
                });
                if holds && !out.contains(&t.name) {
                    out.push(t.name.clone());
                    held.push(t.name.clone());
                }
            }
        }
        out
    }
}

/// A key as words: underscores are spaces and the first letter is a capital.
pub fn spoken(key: &str) -> String {
    let words = key.replace('_', " ");
    let mut chars = words.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}
