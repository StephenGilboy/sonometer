//! JSON that keeps the order in which its fields were written. A model reads a
//! tool's parameters as text, so another order is another question.

use serde::de::{Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Number;
use std::fmt::{Formatter, Result as Written};

#[derive(Clone, Debug, PartialEq)]
pub enum Ordered {
    Null,
    Bool(bool),
    Number(Number),
    Text(String),
    List(Vec<Ordered>),
    Table(Vec<(String, Ordered)>),
}

impl Serialize for Ordered {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => to.serialize_unit(),
            Self::Bool(it) => to.serialize_bool(*it),
            Self::Number(it) => it.serialize(to),
            Self::Text(it) => to.serialize_str(it),
            Self::List(items) => to.collect_seq(items),
            Self::Table(fields) => to.collect_map(fields.iter().map(|(name, it)| (name, it))),
        }
    }
}

impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_any(Read)
    }
}

struct Read;

impl<'de> Visitor<'de> for Read {
    type Value = Ordered;

    fn expecting(&self, to: &mut Formatter) -> Written {
        to.write_str("any JSON")
    }

    fn visit_unit<E: Error>(self) -> Result<Ordered, E> {
        Ok(Ordered::Null)
    }

    fn visit_bool<E: Error>(self, it: bool) -> Result<Ordered, E> {
        Ok(Ordered::Bool(it))
    }

    fn visit_u64<E: Error>(self, it: u64) -> Result<Ordered, E> {
        Ok(Ordered::Number(it.into()))
    }

    fn visit_i64<E: Error>(self, it: i64) -> Result<Ordered, E> {
        Ok(Ordered::Number(it.into()))
    }

    fn visit_f64<E: Error>(self, it: f64) -> Result<Ordered, E> {
        Ok(Number::from_f64(it).map_or(Ordered::Null, Ordered::Number))
    }

    fn visit_str<E: Error>(self, it: &str) -> Result<Ordered, E> {
        Ok(Ordered::Text(it.to_string()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Ordered, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = from.next_element()? {
            items.push(item);
        }
        Ok(Ordered::List(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Ordered, A::Error> {
        let mut fields = Vec::new();
        while let Some(field) = from.next_entry()? {
            fields.push(field);
        }
        Ok(Ordered::Table(fields))
    }
}
