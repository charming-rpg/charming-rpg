//! One limit on the work of a tick: a count of steps, which every unit of
//! work takes from (see The budget of steps in docs/engine/ticks.md). It counts steps, never time, so a tick
//! uses the same on every computer and in every replay.
//!
//! The count is kept for the thread running the tick, so the evaluator,
//! which is made afresh in many places and never changes the world, can
//! take from it without being handed it. Outside a tick, what is shown (a
//! view, a sheet, an explanation, a preview, the log) takes from a smaller
//! budget which each evaluator starts afresh, so content which runs away
//! cannot hold up a request (see The budget of steps in docs/engine/ticks.md).

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::world::Value;

/// The most steps one tick may take before it is halted and rolled back.
pub const STEP_BUDGET: u64 = 1_000_000;

/// The most steps work outside a tick may take, from each evaluator made
/// there, before what it works out is an error.
pub const SHOWN_BUDGET: u64 = 250_000;

/// How many bytes of text cost one step.
const TEXT_PER_STEP: usize = 16;

/// How many of the sources which used most are named when a tick is halted.
const REPORTED_SOURCES: usize = 5;

/// What used the steps, before nothing else is charged: the engine itself.
const ENGINE: &str = "engine";

struct Meter {
    limit: u64,
    left: u64,
    spent: bool,
    /// What is running now, innermost last, which its steps are charged to.
    sources: Vec<String>,
    used: BTreeMap<String, u64>,
}

thread_local! {
    /// The meters of the ticks running on this thread, innermost last. Only
    /// the innermost is charged.
    static METERS: RefCell<Vec<Meter>> = const { RefCell::new(Vec::new()) };
    /// The most steps a tick on this thread has used.
    static MOST_USED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// The steps left to work outside a tick, and whether they ran out.
    static SHOWN_LEFT: std::cell::Cell<(u64, bool)> =
        const { std::cell::Cell::new((SHOWN_BUDGET, false)) };
    /// Whether anything read the Game Time since it was last taken, so a
    /// unit of time which did not can be repeated without running (see
    /// Time passing in docs/engine/time.md).
    static TIME_READ: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Notes that the Game Time was read: by an expression, or by an effect
/// which keeps something for a time. Every read of `time.now` which can
/// happen in a tick calls it.
pub(crate) fn note_time_read() {
    TIME_READ.with(|r| r.set(true));
}

/// Whether the Game Time was read since this was last called.
pub(crate) fn take_time_read() -> bool {
    TIME_READ.with(|r| r.replace(false))
}

/// Gives work outside a tick its whole budget again, as a new evaluator
/// starts. Nothing, in a tick.
pub(crate) fn refill_shown() {
    if METERS.with(|m| m.borrow().is_empty()) {
        SHOWN_LEFT.with(|l| l.set((SHOWN_BUDGET, false)));
    }
}

/// The most steps any tick run on this thread has used, so a test can show
/// that a game stays well under the budget.
pub fn most_used() -> u64 {
    MOST_USED.with(std::cell::Cell::get)
}

/// What a tick used of its budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Usage {
    pub limit: u64,
    pub used: u64,
    /// True if the tick asked for more than was left.
    pub spent: bool,
    /// The steps each source used.
    pub by_source: BTreeMap<String, u64>,
}

impl Usage {
    /// Why a tick was halted, with the sources which used most, most first,
    /// then by name.
    pub fn reason(&self) -> String {
        let mut most: Vec<(&String, &u64)> = self.by_source.iter().collect();
        most.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let named: Vec<String> = most
            .iter()
            .take(REPORTED_SOURCES)
            .map(|(name, steps)| format!("{name} ({steps})"))
            .collect();
        format!(
            "the tick was halted as it used all of its {} steps; most were used by: {}",
            self.limit,
            named.join(", ")
        )
    }
}

/// The budget of a tick, while it runs. Ending it, or dropping it, stops the
/// count.
pub(crate) struct Metered {
    depth: usize,
    ended: Option<Usage>,
}

/// Starts counting a tick's steps, against `limit`.
pub(crate) fn start(limit: u64) -> Metered {
    let depth = METERS.with(|m| {
        let mut meters = m.borrow_mut();
        meters.push(Meter {
            limit,
            left: limit,
            spent: false,
            sources: Vec::new(),
            used: BTreeMap::new(),
        });
        meters.len()
    });
    Metered { depth, ended: None }
}

impl Metered {
    /// Stops counting, and gives what the tick used.
    pub(crate) fn end(&mut self) -> Usage {
        if let Some(usage) = &self.ended {
            return usage.clone();
        }
        let meter = METERS.with(|m| {
            let mut meters = m.borrow_mut();
            meters.truncate(self.depth);
            meters.pop()
        });
        let usage = meter.map_or(
            Usage {
                limit: 0,
                used: 0,
                spent: false,
                by_source: BTreeMap::new(),
            },
            |m| Usage {
                limit: m.limit,
                used: m.limit - m.left,
                spent: m.spent,
                by_source: m.used,
            },
        );
        MOST_USED.with(|m| m.set(m.get().max(usage.used)));
        self.ended = Some(usage.clone());
        usage
    }
}

impl Drop for Metered {
    fn drop(&mut self) {
        self.end();
    }
}

/// While it is held, steps are charged to `name`, e.g. "rule wake_up".
pub(crate) struct Source {
    depth: usize,
}

/// Charges what follows to `name`, until the guard is dropped.
pub(crate) fn source(name: impl std::fmt::Display) -> Source {
    let depth = METERS.with(|m| {
        let mut meters = m.borrow_mut();
        if let Some(meter) = meters.last_mut() {
            meter.sources.push(name.to_string());
        }
        meters.len()
    });
    Source { depth }
}

impl Drop for Source {
    fn drop(&mut self) {
        METERS.with(|m| {
            let mut meters = m.borrow_mut();
            if meters.len() == self.depth
                && let Some(meter) = meters.last_mut()
            {
                meter.sources.pop();
            }
        });
    }
}

/// Takes `steps` from the running tick's budget. An error once the budget is
/// used up, and for every charge after. Outside a tick, from the smaller budget of what is shown.
pub(crate) fn charge(steps: u64) -> Result<(), String> {
    METERS.with(|m| {
        let mut meters = m.borrow_mut();
        let Some(meter) = meters.last_mut() else {
            return SHOWN_LEFT.with(|l| {
                let (left, spent) = l.get();
                if spent || steps > left {
                    l.set((0, true));
                    return Err(shown_text());
                }
                l.set((left - steps, false));
                Ok(())
            });
        };
        if meter.spent {
            return Err(spent_text(meter.limit));
        }
        let taken = steps.min(meter.left);
        meter.left -= taken;
        let name = meter.sources.last().map_or(ENGINE, String::as_str);
        *meter.used.entry(name.to_string()).or_default() += taken;
        if taken < steps {
            meter.spent = true;
            return Err(spent_text(meter.limit));
        }
        Ok(())
    })
}

/// Charges for a value made, by its size, so the budget bounds memory too.
pub(crate) fn charge_size(value: &Value) -> Result<(), String> {
    charge(size(value))
}

/// Charges for text written, by its length.
pub(crate) fn charge_text(text: &str) -> Result<(), String> {
    charge(text_steps(text))
}

fn spent_text(limit: u64) -> String {
    format!("the tick used all of its {limit} steps")
}

fn shown_text() -> String {
    format!(
        "this took more than the {SHOWN_BUDGET} steps allowed to work it out for showing; the game's author must make it simpler"
    )
}

fn text_steps(text: &str) -> u64 {
    u64::try_from(text.len() / TEXT_PER_STEP).unwrap_or(u64::MAX)
}

/// What a value costs to make: one step for each item of a list or field of
/// an object, with what is in it, and one for every 16 bytes of text.
pub(crate) fn size(value: &Value) -> u64 {
    match value {
        Value::String(s) => text_steps(s),
        Value::List(items) => items
            .iter()
            .fold(0u64, |n, v| n.saturating_add(1).saturating_add(size(v))),
        Value::Object(fields) => fields.iter().fold(0u64, |n, (k, v)| {
            n.saturating_add(1)
                .saturating_add(text_steps(k))
                .saturating_add(size(v))
        }),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_shown_outside_a_tick_has_a_smaller_budget_each_evaluator_refills() {
        refill_shown();
        assert_eq!(charge(SHOWN_BUDGET), Ok(()));
        assert!(charge(1).is_err());
        assert!(charge(0).is_err(), "once spent, every charge fails");
        refill_shown();
        assert_eq!(charge(1), Ok(()));
        // A tick's own meter is not touched, and does not refill it
        let mut metered = start(10);
        refill_shown();
        assert_eq!(charge(10), Ok(()));
        metered.end();
        assert_eq!(charge(SHOWN_BUDGET - 1), Ok(()));
        assert!(charge(1).is_err());
    }

    #[test]
    fn a_tick_is_halted_once_its_steps_are_used() {
        let mut metered = start(10);
        {
            let _s = source("rule a");
            assert_eq!(charge(6), Ok(()));
        }
        assert!(charge(5).is_err());
        // Once spent, every charge fails, however small.
        assert!(charge(0).is_err());
        let usage = metered.end();
        assert!(usage.spent);
        assert_eq!(usage.used, 10);
        assert_eq!(usage.by_source.get("rule a"), Some(&6));
        assert_eq!(usage.by_source.get("engine"), Some(&4));
        // Ended, nothing counts.
        assert_eq!(charge(100), Ok(()));
    }

    #[test]
    fn ticks_inside_ticks_count_apart() {
        let mut outer = start(100);
        charge(5).unwrap();
        let mut inner = start(10);
        charge(3).unwrap();
        assert_eq!(inner.end().used, 3);
        charge(1).unwrap();
        assert_eq!(outer.end().used, 6);
    }

    #[test]
    fn a_list_costs_its_items() {
        let list = Value::List(vec![
            Value::Bool(true),
            Value::List(vec![Value::Bool(true), Value::Bool(false)]),
        ]);
        assert_eq!(size(&list), 4);
        assert_eq!(size(&Value::String("x".repeat(40))), 2);
    }
}
