//! The fields of a file that decker does not know.
//!
//! Another program, or a newer decker, may have written them. They are not dropped, and they do not keep the file from
//! opening: they are taken out while it is read, kept as the text of their value, and written again with the rest.
//!
//! [`Unread`] has them by their name as TOML writes it. A field inside a group has its way there too: `page.gutter`.
//! What reads a structure of `serde` and gives back what the structure has no place for is [`read`].

use std::collections::BTreeMap;

use serde::de::{DeserializeOwned, DeserializeSeed, Deserializer, IntoDeserializer, MapAccess, Visitor};
use toml::{Table, Value};

/// Fields decker does not know: their names, each with its value as TOML writes it.
pub type Unread = BTreeMap<String, String>;

/// A name as TOML writes it: between quotes when it has more than letters, digits, `-` and `_`.
fn key(name: &str) -> String {
    let is_bare = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if !name.is_empty() && name.chars().all(is_bare) {
        name.to_string()
    } else {
        Value::String(name.to_string()).to_string()
    }
}

/// The name of a field at the top of a file, from how it is written.
///
/// ```
/// assert_eq!(decker_layout::unread::name("\"door sign\""), "door sign");
/// assert_eq!(decker_layout::unread::name("room"), "room");
/// ```
pub fn name(key: &str) -> String {
    let one = format!("{key} = 0").parse::<Table>().ok().and_then(|table| table.into_iter().next());
    one.map_or_else(|| key.to_string(), |(name, _)| name)
}

/// The fields of a table, to keep them.
///
/// ```
/// use decker_layout::unread::{kept, table};
///
/// let fields = "room = 3\n\"door sign\" = \"B\"".parse().expect("a table");
/// let unread = kept(&fields);
/// assert_eq!(unread["\"door sign\""], "\"B\"");
/// assert_eq!(table(&unread), fields);
/// ```
pub fn kept(fields: &Table) -> Unread {
    fields.iter().map(|(name, value)| (key(name), value.to_string())).collect()
}

/// The fields as a table, each in the group it was in.
pub fn table(unread: &Unread) -> Table {
    let mut all = Table::new();
    for (name, value) in unread {
        // One that cannot be read, which nothing here writes, has nothing to give.
        if let Ok(one) = format!("{name} = {value}").parse::<Table>() {
            crate::store::overlay(&mut all, &one);
        }
    }
    all
}

/// How a structure of a file keeps the fields it does not know, among its own: with
/// `#[serde(flatten, with = "decker_layout::unread::among")]` on a field of the type [`Unread`].
pub mod among {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::{kept, table, Unread};

    /// Writes the fields.
    ///
    /// # Errors
    ///
    /// Those of the format.
    pub fn serialize<S: Serializer>(unread: &Unread, serializer: S) -> Result<S::Ok, S::Error> {
        table(unread).serialize(serializer)
    }

    /// Reads the fields that are left.
    ///
    /// # Errors
    ///
    /// When a value is not one TOML has.
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Unread, D::Error> {
        toml::Table::deserialize(deserializer).map(|fields| kept(&fields))
    }
}

/// Reads a structure from a table, with what the structure has no field for, in it or in its groups.
///
/// # Errors
///
/// When a field that is known has a value that cannot be read.
pub fn read<T: DeserializeOwned>(fields: Table) -> Result<(T, Unread), toml::de::Error> {
    let mut unread = Unread::new();
    let known = T::deserialize(Known { value: Value::Table(fields), way: String::new(), unread: &mut unread })?;
    Ok((known, unread))
}

/// A value being read, that notes the fields nobody asks for.
///
/// `serde` reads a structure by asking a `Deserializer` for it, with the names of its fields: that is where the others
/// can be told. Everything but a structure is read by [`Value`] itself.
struct Known<'a> {
    /// The value.
    value: Value,
    /// The names of the groups it is in, each followed by a point.
    way: String,
    /// The fields nobody asked for so far.
    unread: &'a mut Unread,
}

impl<'de> Deserializer<'de> for Known<'_> {
    type Error = toml::de::Error;

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        let Known { value, way, unread } = self;
        let Value::Table(table) = value else { return value.deserialize_any(visitor) };
        let mut known = Vec::new();
        for (name, value) in table {
            if fields.contains(&name.as_str()) {
                known.push((name, value));
            } else {
                unread.insert(format!("{way}{}", key(&name)), value.to_string());
            }
        }
        visitor.visit_map(Fields { left: known.into_iter(), next: None, way, unread })
    }

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        self.value.deserialize_any(visitor)
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        self.value.deserialize_option(visitor)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.value.deserialize_newtype_struct(name, visitor)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.value.deserialize_enum(name, variants, visitor)
    }

    // What TOML has says what it is: the other questions have the same answer.
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        unit unit_struct seq tuple tuple_struct map identifier ignored_any
    }
}

/// The fields of a structure being given one by one.
struct Fields<'a> {
    /// Those not given yet.
    left: std::vec::IntoIter<(String, Value)>,
    /// The name and the value of the field whose name was given last.
    next: Option<(String, Value)>,
    /// The way to the structure.
    way: String,
    /// The fields nobody asked for so far.
    unread: &'a mut Unread,
}

impl<'de> MapAccess<'de> for Fields<'_> {
    type Error = toml::de::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, Self::Error> {
        self.next = self.left.next();
        let Some((name, _)) = &self.next else { return Ok(None) };
        seed.deserialize(name.clone().into_deserializer()).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Self::Error> {
        // `serde` asks for a value only after its name.
        let Some((name, value)) = self.next.take() else {
            return Err(serde::de::Error::custom("a value was asked for before its name"));
        };
        let place = format!("{}{name}", self.way);
        let known = Known { value, way: format!("{place}."), unread: &mut *self.unread };
        // The message says what is wrong; where is said here.
        seed.deserialize(known).map_err(|fault| {
            let said = fault.message().trim_end();
            serde::de::Error::custom(if said.contains(" in `") { said.into() } else { format!("{said} in `{place}`") })
        })
    }
}
