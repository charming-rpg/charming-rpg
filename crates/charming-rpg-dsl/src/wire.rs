//! Which form a value takes in JSON: the form it is stored in, or the API's
//! (see Types of its own in docs/API.md).
//!
//! A value, an area and an input are stored as they always have been, e.g.
//! `{"Number": "40.1"}`, so every world file and library character reads as
//! it did. The API sends and reads them tagged by `kind`, e.g. `{"kind":
//! "number", "value": "40.1"}`. One type has both forms, and the form is
//! chosen by the thread writing or reading it: stored, unless it is inside
//! `wire`.
//!
//! The switch is only ever on while a value is written or read, never
//! around anything else, so storage, which writes inside a request too,
//! never meets it. The server's answers and bodies turn it on (`Json` and
//! `Sent` in its API), as do `charming-rpg remote` and the module in the
//! browser, which speak only the API's form.

use std::cell::Cell;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

thread_local! {
    static WIRE: Cell<bool> = const { Cell::new(false) };
    static SPANS_OFF: Cell<bool> = const { Cell::new(false) };
}

/// Whether what is written or read now is in the API's form.
pub fn on() -> bool {
    WIRE.with(Cell::get)
}

/// Runs `f` with values in the API's form, as it was after, even if `f`
/// panics.
pub fn wire<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            WIRE.with(|w| w.set(self.0));
        }
    }
    let _restore = Restore(WIRE.with(|w| w.replace(true)));
    f()
}

/// Whether the source spans of what is written now are left out: the
/// browser's module has no source files, so a span says nothing there
/// (see `module`).
pub fn spans_off() -> bool {
    SPANS_OFF.with(Cell::get)
}

/// For a field `span: Option<Span>`: it is not written if it is none, nor
/// inside `module`. Reading needs nothing, as an absent span is none.
pub fn no_span(span: &Option<crate::diag::Span>) -> bool {
    span.is_none() || spans_off()
}

/// Runs `f` with values in the API's form and with no source spans, as the
/// browser's module is sent a game system (see Drafts in docs/API.md).
pub fn module<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SPANS_OFF.with(|w| w.set(self.0));
        }
    }
    let _restore = Restore(SPANS_OFF.with(|w| w.replace(true)));
    wire(f)
}

/// Runs `f` with values as they are stored, and with no source spans, for
/// something which reads the game as data, e.g. to find what it names.
pub fn stored<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(bool, bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            WIRE.with(|w| w.set(self.0));
            SPANS_OFF.with(|w| w.set(self.1));
        }
    }
    let _restore = Restore(
        WIRE.with(|w| w.replace(false)),
        SPANS_OFF.with(|w| w.replace(true)),
    );
    f()
}

/// Something written, or read, in the API's form, e.g. a value inside
/// `json!`, which writes it as it is built: `json!({"actions": Wire(&actions)})`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wire<T>(pub T);

impl<T: Serialize> Serialize for Wire<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        wire(|| self.0.serialize(serializer))
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Wire<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        wire(|| T::deserialize(deserializer)).map(Wire)
    }
}

/// Writes `value` as JSON in the API's form.
pub fn to_value<T: Serialize>(value: T) -> serde_json::Result<serde_json::Value> {
    wire(|| serde_json::to_value(value))
}

/// The enums tagged as they are stored, by their variant's name, which have
/// both variants with nothing and variants with something, by name, as
/// serde gives it. A variant with nothing of one of
/// these is `{"kind": "round_over"}`, so every variant of the enum reads the
/// same way; of any other enum, whose variants are all names, it is the name,
/// `"player"`, as a role or a status's end is. `the_mixed_enums_are_named`,
/// in `tests/wire.rs`, holds this to the sources.
pub const MIXED: [&str; 14] = [
    "AskKind",
    "AttrType",
    "ComponentKind",
    "Cover",
    "EffectKind",
    "ExprKind",
    "LayerChange",
    "ModifierEffect",
    "ShownTo",
    "SiteChange",
    "StepKind",
    "TriggerWho",
    "TurnCommand",
    "TurnEntry",
];

/// Something written as it is stored, but with every enum in it tagged by
/// `kind`, as the API's rules say (see Tags in docs/API.md), for a type the
/// engine stores externally tagged and the API only sends, such as a
/// Timeline entry, rather than a type of the API's own beside each of its
/// kinds. Its variant is in snake_case: one with fields has them beside
/// `kind`, `{"kind": "roll", "rng_before": ...}`; one with one value has it
/// as `value`, and one with more has them as a list in `value`; and one with
/// nothing is `{"kind": "round_over"}` if its enum is `MIXED`, or else its
/// name, `"player"`. Only for writing: what is tagged is never read back.
///
/// It is written in the API's form, so a value or an input in it is too.
pub struct Tagged<T>(pub T);

impl<T: Serialize> Serialize for Tagged<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        wire(|| self.0.serialize(Retag(serializer)))
    }
}

/// `value`, retagged, as a field of something retagged.
struct Inner<'a, T: ?Sized>(&'a T);

impl<T: Serialize + ?Sized> Serialize for Inner<'_, T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(Retag(serializer))
    }
}

/// A variant's name in snake_case: `RoundOver` is `round_over`, and one
/// renamed already, `expired`, stays as it is.
fn snake(variant: &str) -> String {
    let mut out = String::with_capacity(variant.len() + 4);
    for (i, c) in variant.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// A serializer which writes as `S` does, but tags every enum by `kind`.
struct Retag<S>(S);

/// A compound being written, whose parts are retagged.
struct Parts<C>(C);

/// A variant's fields or values, written as a map with its `kind` first.
struct Variant<M> {
    map: M,
    values: Vec<serde_json::Value>,
}

use serde::ser::{
    Error as _, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant,
    SerializeTuple, SerializeTupleStruct, SerializeTupleVariant,
};

impl<S: Serializer> Serializer for Retag<S> {
    type Ok = S::Ok;
    type Error = S::Error;
    type SerializeSeq = Parts<S::SerializeSeq>;
    type SerializeTuple = Parts<S::SerializeTuple>;
    type SerializeTupleStruct = Parts<S::SerializeTupleStruct>;
    type SerializeTupleVariant = Variant<S::SerializeMap>;
    type SerializeMap = Parts<S::SerializeMap>;
    type SerializeStruct = Parts<S::SerializeStruct>;
    type SerializeStructVariant = Variant<S::SerializeMap>;

    fn serialize_bool(self, v: bool) -> Result<S::Ok, S::Error> {
        self.0.serialize_bool(v)
    }
    fn serialize_i8(self, v: i8) -> Result<S::Ok, S::Error> {
        self.0.serialize_i8(v)
    }
    fn serialize_i16(self, v: i16) -> Result<S::Ok, S::Error> {
        self.0.serialize_i16(v)
    }
    fn serialize_i32(self, v: i32) -> Result<S::Ok, S::Error> {
        self.0.serialize_i32(v)
    }
    fn serialize_i64(self, v: i64) -> Result<S::Ok, S::Error> {
        self.0.serialize_i64(v)
    }
    fn serialize_i128(self, v: i128) -> Result<S::Ok, S::Error> {
        self.0.serialize_i128(v)
    }
    fn serialize_u8(self, v: u8) -> Result<S::Ok, S::Error> {
        self.0.serialize_u8(v)
    }
    fn serialize_u16(self, v: u16) -> Result<S::Ok, S::Error> {
        self.0.serialize_u16(v)
    }
    fn serialize_u32(self, v: u32) -> Result<S::Ok, S::Error> {
        self.0.serialize_u32(v)
    }
    fn serialize_u64(self, v: u64) -> Result<S::Ok, S::Error> {
        self.0.serialize_u64(v)
    }
    fn serialize_u128(self, v: u128) -> Result<S::Ok, S::Error> {
        self.0.serialize_u128(v)
    }
    // No game value is a float (see Stable maths in AGENTS.md), but serde
    // asks for these all the same.
    fn serialize_f32(self, v: f32) -> Result<S::Ok, S::Error> {
        self.0.serialize_f32(v)
    }
    fn serialize_f64(self, v: f64) -> Result<S::Ok, S::Error> {
        self.0.serialize_f64(v)
    }
    fn serialize_char(self, v: char) -> Result<S::Ok, S::Error> {
        self.0.serialize_char(v)
    }
    fn serialize_str(self, v: &str) -> Result<S::Ok, S::Error> {
        self.0.serialize_str(v)
    }
    fn serialize_bytes(self, v: &[u8]) -> Result<S::Ok, S::Error> {
        self.0.serialize_bytes(v)
    }
    fn serialize_none(self) -> Result<S::Ok, S::Error> {
        self.0.serialize_none()
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<S::Ok, S::Error> {
        self.0.serialize_some(&Inner(value))
    }
    fn serialize_unit(self) -> Result<S::Ok, S::Error> {
        self.0.serialize_unit()
    }
    fn serialize_unit_struct(self, name: &'static str) -> Result<S::Ok, S::Error> {
        self.0.serialize_unit_struct(name)
    }
    fn serialize_unit_variant(
        self,
        name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> Result<S::Ok, S::Error> {
        if MIXED.contains(&name) {
            let mut map = self.0.serialize_map(Some(1))?;
            map.serialize_entry("kind", &snake(variant))?;
            map.end()
        } else {
            self.0.serialize_str(&snake(variant))
        }
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        value: &T,
    ) -> Result<S::Ok, S::Error> {
        self.0.serialize_newtype_struct(name, &Inner(value))
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<S::Ok, S::Error> {
        let mut map = self.0.serialize_map(Some(2))?;
        map.serialize_entry("kind", &snake(variant))?;
        map.serialize_entry("value", &Inner(value))?;
        map.end()
    }
    fn serialize_seq(self, len: Option<usize>) -> Result<Self::SerializeSeq, S::Error> {
        self.0.serialize_seq(len).map(Parts)
    }
    fn serialize_tuple(self, len: usize) -> Result<Self::SerializeTuple, S::Error> {
        self.0.serialize_tuple(len).map(Parts)
    }
    fn serialize_tuple_struct(
        self,
        name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleStruct, S::Error> {
        self.0.serialize_tuple_struct(name, len).map(Parts)
    }
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleVariant, S::Error> {
        let mut map = self.0.serialize_map(Some(2))?;
        map.serialize_entry("kind", &snake(variant))?;
        Ok(Variant {
            map,
            values: Vec::with_capacity(len),
        })
    }
    fn serialize_map(self, len: Option<usize>) -> Result<Self::SerializeMap, S::Error> {
        self.0.serialize_map(len).map(Parts)
    }
    fn serialize_struct(
        self,
        name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStruct, S::Error> {
        self.0.serialize_struct(name, len).map(Parts)
    }
    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStructVariant, S::Error> {
        let mut map = self.0.serialize_map(Some(len + 1))?;
        map.serialize_entry("kind", &snake(variant))?;
        Ok(Variant {
            map,
            values: Vec::new(),
        })
    }
    fn is_human_readable(&self) -> bool {
        self.0.is_human_readable()
    }
}

impl<C: SerializeSeq> SerializeSeq for Parts<C> {
    type Ok = C::Ok;
    type Error = C::Error;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), C::Error> {
        self.0.serialize_element(&Inner(value))
    }
    fn end(self) -> Result<C::Ok, C::Error> {
        self.0.end()
    }
}

impl<C: SerializeTuple> SerializeTuple for Parts<C> {
    type Ok = C::Ok;
    type Error = C::Error;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), C::Error> {
        self.0.serialize_element(&Inner(value))
    }
    fn end(self) -> Result<C::Ok, C::Error> {
        self.0.end()
    }
}

impl<C: SerializeTupleStruct> SerializeTupleStruct for Parts<C> {
    type Ok = C::Ok;
    type Error = C::Error;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), C::Error> {
        self.0.serialize_field(&Inner(value))
    }
    fn end(self) -> Result<C::Ok, C::Error> {
        self.0.end()
    }
}

impl<C: SerializeMap> SerializeMap for Parts<C> {
    type Ok = C::Ok;
    type Error = C::Error;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), C::Error> {
        self.0.serialize_key(&Inner(key))
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), C::Error> {
        self.0.serialize_value(&Inner(value))
    }
    fn end(self) -> Result<C::Ok, C::Error> {
        self.0.end()
    }
}

impl<C: SerializeStruct> SerializeStruct for Parts<C> {
    type Ok = C::Ok;
    type Error = C::Error;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), C::Error> {
        self.0.serialize_field(key, &Inner(value))
    }
    fn skip_field(&mut self, key: &'static str) -> Result<(), C::Error> {
        self.0.skip_field(key)
    }
    fn end(self) -> Result<C::Ok, C::Error> {
        self.0.end()
    }
}

impl<M: SerializeMap> SerializeStructVariant for Variant<M> {
    type Ok = M::Ok;
    type Error = M::Error;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), M::Error> {
        self.map.serialize_entry(key, &Inner(value))
    }
    fn end(self) -> Result<M::Ok, M::Error> {
        self.map.end()
    }
}

impl<M: SerializeMap> SerializeTupleVariant for Variant<M> {
    type Ok = M::Ok;
    type Error = M::Error;
    // Kept until the end, as a map's entry is written whole
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), M::Error> {
        let value = serde_json::to_value(Inner(value)).map_err(M::Error::custom)?;
        self.values.push(value);
        Ok(())
    }
    fn end(mut self) -> Result<M::Ok, M::Error> {
        self.map.serialize_entry("value", &self.values)?;
        self.map.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize)]
    enum Mixed {
        Struck { hits: u32 },
        Named(u32, String),
        One(Vec<Mixed>),
    }

    #[derive(Serialize)]
    enum Who {
        Player,
        Gm,
    }

    #[derive(Serialize)]
    #[serde(rename_all = "snake_case")]
    enum End {
        TimeUp,
    }

    #[test]
    fn every_enum_is_tagged_by_kind_in_snake_case() {
        let value = serde_json::to_value(Tagged(Mixed::One(vec![
            Mixed::Struck { hits: 2 },
            Mixed::Named(3, "Uugh".into()),
        ])))
        .unwrap();
        assert_eq!(
            value,
            serde_json::json!({"kind": "one", "value": [
                {"kind": "struck", "hits": 2},
                {"kind": "named", "value": [3, "Uugh"]},
            ]})
        );
        // An enum of names alone is its name, as written or renamed
        let names = serde_json::to_value(Tagged((Who::Player, Who::Gm, End::TimeUp))).unwrap();
        assert_eq!(names, serde_json::json!(["player", "gm", "time_up"]));
        assert_eq!(snake("RoundOver"), "round_over");
        assert_eq!(snake("expired"), "expired");
    }

    #[test]
    fn the_switch_is_put_back_after_a_panic() {
        assert!(!on());
        let caught = std::panic::catch_unwind(|| wire(|| panic!("in the API's form")));
        assert!(caught.is_err());
        assert!(!on(), "the stored form again");
        assert!(wire(|| wire(on)), "nested");
        assert!(!on());
    }
}
