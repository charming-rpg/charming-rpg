//! Throwing dice: terms in the order written, each die and then its
//! explosions before the next die, with the world's generator (see
//! Dice in docs/dsl/dice.md). A roll of `NdM` with no explosions draws exactly as many
//! numbers as it has dice, as it always has. Dice thrown by hand come a
//! throw at once: all a roll's own dice, then each explosion, each a throw
//! of its own (see Real dice in docs/engine/randomness.md).

use charming_rpg_dsl::dice::{Dice, Face, MOST_THROWN, Sides, Term};
use charming_rpg_dsl::model::GameDefinition;

use crate::rng;
use crate::timeline::{Answerer, DieRecord};
use crate::world::WantedDie;

/// What the dice are thrown for: who added them, whether they subtract, and
/// the roll's term they belong to.
#[derive(Default, Clone, Copy)]
pub(crate) struct For<'a> {
    pub source: Option<&'a str>,
    pub negative: bool,
    pub term: Option<&'a str>,
    /// The place among the roll's notation terms of the first term thrown.
    pub group: u32,
}

/// How many dice `dice` have thrown, parts of dice which compounded
/// included, so a roll stops exploding at the limit.
pub(crate) fn thrown(dice: &[DieRecord]) -> usize {
    dice.iter().map(|d| d.parts.len().max(1)).sum()
}

/// A declared die's faces, or none for `NdM`.
fn declared<'g>(game: &'g GameDefinition, term: &Term) -> &'g [Face] {
    match &term.sides {
        Sides::Numbered(_) => &[],
        Sides::Named(name) => game.die_faces(name).unwrap_or(&[]),
    }
}

/// Why dice are thrown, which a throw by hand says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Throwing {
    /// A roll's dice, or dice added to it.
    Roll,
    /// A die an explosion adds.
    Explosion,
    /// A die thrown again.
    Again,
}

/// Where faces come from.
pub(crate) trait Thrower {
    type Error;
    /// Whether a throw comes whole, as dice thrown by hand do, and not die
    /// by die from the generator.
    fn by_hand(&self) -> bool;
    /// The numbers of a throw of `dice`, each from 1 to its sides, in
    /// order, and who entered them, if someone did.
    fn throw(
        &mut self,
        dice: &[WantedDie],
        why: Throwing,
    ) -> Result<(Vec<u32>, Option<Answerer>), Self::Error>;
}

/// The world's generator, which never fails.
pub(crate) struct Generator<'a>(pub &'a mut u64);

impl Thrower for Generator<'_> {
    type Error = std::convert::Infallible;
    fn by_hand(&self) -> bool {
        false
    }
    fn throw(
        &mut self,
        dice: &[WantedDie],
        _why: Throwing,
    ) -> Result<(Vec<u32>, Option<Answerer>), Self::Error> {
        Ok((
            dice.iter()
                .map(|d| rng::roll_die(self.0, d.sides))
                .collect(),
            None,
        ))
    }
}

/// What came of a throw which cannot fail.
pub(crate) fn surely<T>(thrown: Result<T, std::convert::Infallible>) -> T {
    match thrown {
        Ok(t) => t,
        Err(never) => match never {},
    }
}

/// The die a term throws.
pub(crate) fn wanted(game: &GameDefinition, term: &Term) -> WantedDie {
    WantedDie {
        sides: term.faces(declared(game, term)),
        die: match &term.sides {
            Sides::Numbered(_) => None,
            Sides::Named(name) => Some(name.clone()),
        },
    }
}

/// Throws `dice` onto the end of `out`, and works out which of each term's
/// dice are kept. Gives whether it stopped exploding at the limit.
pub(crate) fn throw<T: Thrower>(
    src: &mut T,
    game: &GameDefinition,
    dice: &Dice,
    at: For,
    out: &mut Vec<DieRecord>,
) -> Result<bool, T::Error> {
    let mut stopped = false;
    // By hand, the notation's dice are one throw, before any explodes.
    let mut first = if src.by_hand() {
        let all: Vec<WantedDie> = dice
            .terms
            .iter()
            .flat_map(|t| std::iter::repeat_n(wanted(game, t), t.count as usize))
            .collect();
        let (faces, by) = src.throw(&all, Throwing::Roll)?;
        faces.into_iter().map(|f| (f, by)).collect()
    } else {
        Vec::new()
    }
    .into_iter();
    // Every die the notation names is thrown, so explosions stop early
    // enough to leave room for those still to come.
    let mut left = dice.count() as usize;
    for (i, term) in dice.terms.iter().enumerate() {
        let start = out.len();
        let at = For {
            group: at.group + u32::try_from(i).unwrap_or(u32::MAX),
            ..at
        };
        for _ in 0..term.count {
            left -= 1;
            let limit = MOST_THROWN.saturating_sub(left);
            let die = first.next().ok_or(Throwing::Roll);
            stopped |= throw_die(src, game, term, at, limit, out, die)?;
        }
        keep(term, &mut out[start..]);
    }
    Ok(stopped)
}

/// Which of a term's dice are kept, by number, among those still part of
/// the roll.
pub(crate) fn keep(term: &Term, dice: &mut [DieRecord]) {
    let live: Vec<usize> = (0..dice.len()).filter(|i| !dice[*i].dropped).collect();
    let faces: Vec<i64> = live.iter().map(|i| dice[*i].face).collect();
    for (i, k) in live.into_iter().zip(term.kept(&faces)) {
        dice[i].kept = k;
    }
}

/// Throws one die of `term` onto the end of `out`, with its explosions: a
/// die which compounds adds each to itself, and one which does not adds a
/// new die after it, until the roll has thrown `limit` dice. Gives whether
/// it stopped there. `first` is its number and who entered it, if it was
/// thrown already as part of a throw by hand, or else why it is thrown.
pub(crate) fn throw_die<T: Thrower>(
    src: &mut T,
    game: &GameDefinition,
    term: &Term,
    at: For,
    limit: usize,
    out: &mut Vec<DieRecord>,
    first: Result<(u32, Option<Answerer>), Throwing>,
) -> Result<bool, T::Error> {
    let one = [wanted(game, term)];
    let mut next = |why| -> Result<(u32, Option<Answerer>), T::Error> {
        let (faces, by) = src.throw(&one, why)?;
        Ok((faces.first().copied().unwrap_or(1), by))
    };
    let faces = declared(game, term);
    let sides = term.faces(faces);
    let die = match &term.sides {
        Sides::Numbered(_) => None,
        Sides::Named(name) => Some(name.as_str()),
    };
    let threshold = term.threshold(faces);
    let explodes = |f: &Face| threshold.is_some_and(|t| f.value.is_some_and(|v| v >= t));
    let compound = term.explode.is_some_and(|e| e.compound);
    let mut count = thrown(out);
    let record = |face: &Face, by: Option<Answerer>| {
        let mut d = DieRecord::new(sides, face, die);
        d.source = at.source.map(str::to_string);
        d.negative = at.negative;
        d.term = at.term.map(str::to_string);
        d.group = at.group;
        d.entered = by;
        d
    };
    let (n, by) = match first {
        Ok(thrown) => thrown,
        Err(why) => next(why)?,
    };
    let mut face = term.face(n, faces);
    count += 1;
    let mut first = record(&face, by);
    let mut parent = out.len();
    if compound {
        while explodes(&face) {
            if count >= limit {
                out.push(first);
                return Ok(true);
            }
            face = term.face(next(Throwing::Explosion)?.0, faces);
            count += 1;
            if first.parts.is_empty() {
                first.parts.push(first.face);
            }
            let value = face.value.unwrap_or(0);
            first.parts.push(value);
            first.face = first.face.saturating_add(value);
            first.symbols.extend(face.symbols.iter().cloned());
        }
        out.push(first);
        return Ok(false);
    }
    out.push(first);
    while explodes(&face) {
        if count >= limit {
            return Ok(true);
        }
        let (n, by) = next(Throwing::Explosion)?;
        face = term.face(n, faces);
        count += 1;
        let mut d = record(&face, by);
        d.exploded_from = Some(parent);
        parent = out.len();
        out.push(d);
    }
    Ok(false)
}

/// What dice showed, as the Timeline says it, e.g. `5d10!: 10, !4, 3`.
pub(crate) fn shown<'a>(dice: impl Iterator<Item = &'a DieRecord>) -> String {
    dice.map(DieRecord::text).collect::<Vec<_>>().join(", ")
}
