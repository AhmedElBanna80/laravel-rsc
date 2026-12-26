//! Arguments as text, for the key of the cache. Not JSON: that writes `NaN` and infinity
//! as `null`, so that others would get what was made for those. A map is sorted, because
//! the order in a `HashMap` is another one in each process.
use std::fmt::{self, Write as _};

use serde::ser::{self, Serialize, Serializer};

#[derive(Debug)]
pub(crate) struct NoKey(String);

impl fmt::Display for NoKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "an argument cannot be the key of the cache: {}", self.0)
    }
}
impl std::error::Error for NoKey {}
impl ser::Error for NoKey {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

pub(crate) fn key_of<T: Serialize + ?Sized>(value: &T) -> Result<String, NoKey> {
    value.serialize(Key)
}

struct Key;

/// Parts between `(` and `)`, each with a `,` after it. Text in them is quoted.
pub(crate) struct Parts {
    name: String,
    parts: Vec<String>,
    sorted: bool,
}

impl Parts {
    fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            parts: Vec::new(),
            sorted: false,
        }
    }
    fn add<T: Serialize + ?Sized>(&mut self, name: &str, value: &T) -> Result<(), NoKey> {
        self.parts.push(format!("{name}{}", key_of(value)?));
        Ok(())
    }
    fn close(mut self) -> String {
        if self.sorted {
            self.parts.sort();
        }
        let mut key = self.name + "(";
        for part in self.parts {
            let _ = write!(key, "{part},");
        }
        key + ")"
    }
}

macro_rules! plain {
    ($($method:ident $type:ty),*) => {$(
        fn $method(self, value: $type) -> Result<String, NoKey> {
            Ok(format!("{value:?}"))
        }
    )*};
}

type Name = &'static str;

impl Serializer for Key {
    type Ok = String;
    type Error = NoKey;
    type SerializeSeq = Parts;
    type SerializeTuple = Parts;
    type SerializeTupleStruct = Parts;
    type SerializeTupleVariant = Parts;
    type SerializeMap = Parts;
    type SerializeStruct = Parts;
    type SerializeStructVariant = Parts;

    plain!(
        serialize_bool bool, serialize_i8 i8, serialize_i16 i16, serialize_i32 i32,
        serialize_i64 i64, serialize_i128 i128, serialize_u8 u8, serialize_u16 u16,
        serialize_u32 u32, serialize_u64 u64, serialize_u128 u128, serialize_f32 f32,
        serialize_f64 f64, serialize_char char, serialize_str &str, serialize_bytes &[u8]
    );
    fn serialize_none(self) -> Result<String, NoKey> {
        Ok("none".to_owned())
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<String, NoKey> {
        Ok(format!("some {}", key_of(value)?))
    }
    fn serialize_unit(self) -> Result<String, NoKey> {
        Ok("unit".to_owned())
    }
    fn serialize_unit_struct(self, _: Name) -> Result<String, NoKey> {
        self.serialize_unit()
    }
    fn serialize_unit_variant(self, _: Name, at: u32, _: Name) -> Result<String, NoKey> {
        Ok(format!("#{at}"))
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: Name,
        value: &T,
    ) -> Result<String, NoKey> {
        key_of(value)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: Name,
        at: u32,
        _: Name,
        value: &T,
    ) -> Result<String, NoKey> {
        Ok(format!("#{at} {}", key_of(value)?))
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Parts, NoKey> {
        Ok(Parts::new(""))
    }
    fn serialize_tuple(self, _: usize) -> Result<Parts, NoKey> {
        Ok(Parts::new(""))
    }
    fn serialize_tuple_struct(self, _: Name, _: usize) -> Result<Parts, NoKey> {
        Ok(Parts::new(""))
    }
    fn serialize_tuple_variant(self, _: Name, at: u32, _: Name, _: usize) -> Result<Parts, NoKey> {
        Ok(Parts::new(format!("#{at}")))
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Parts, NoKey> {
        let mut parts = Parts::new("");
        parts.sorted = true;
        Ok(parts)
    }
    fn serialize_struct(self, _: Name, _: usize) -> Result<Parts, NoKey> {
        Ok(Parts::new(""))
    }
    fn serialize_struct_variant(self, _: Name, at: u32, _: Name, _: usize) -> Result<Parts, NoKey> {
        Ok(Parts::new(format!("#{at}")))
    }
}

macro_rules! items {
    ($($trait:ident $method:ident),*) => {$(
        impl ser::$trait for Parts {
            type Ok = String;
            type Error = NoKey;
            fn $method<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), NoKey> {
                self.add("", value)
            }
            fn end(self) -> Result<String, NoKey> {
                Ok(self.close())
            }
        }
    )*};
}
items!(
    SerializeSeq serialize_element,
    SerializeTuple serialize_element,
    SerializeTupleStruct serialize_field,
    SerializeTupleVariant serialize_field
);

macro_rules! fields {
    ($($trait:ident),*) => {$(
        impl ser::$trait for Parts {
            type Ok = String;
            type Error = NoKey;
            fn serialize_field<T: Serialize + ?Sized>(
                &mut self,
                name: Name,
                value: &T,
            ) -> Result<(), NoKey> {
                self.add(&format!("{name:?}:"), value)
            }
            fn end(self) -> Result<String, NoKey> {
                Ok(self.close())
            }
        }
    )*};
}
fields!(SerializeStruct, SerializeStructVariant);

impl ser::SerializeMap for Parts {
    type Ok = String;
    type Error = NoKey;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), NoKey> {
        self.add("", key)
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), NoKey> {
        let value = key_of(value)?;
        let part = self
            .parts
            .last_mut()
            .ok_or_else(|| NoKey("a value without a key".into()))?;
        let _ = write!(part, ":{value}");
        Ok(())
    }
    fn end(self) -> Result<String, NoKey> {
        Ok(self.close())
    }
}
