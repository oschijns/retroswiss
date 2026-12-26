use crate::{List, Str};
use core::fmt;
use std::fmt::Write;

/// Mutable path to an element
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct MutPath(pub Vec<Str>);

/// Non-mutable path to an element
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Path(pub List<Str>);

impl Default for MutPath {
    #[inline]
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl MutPath {
    /// Allocate a mutable path with the given capacity
    #[inline]
    pub fn with_capacity(capacity: usize) -> Self {
        Self(Vec::with_capacity(capacity))
    }

    /// Push an element in the path
    #[inline]
    pub fn push(&mut self, elem: String) -> &Self {
        self.0.push(elem.into_boxed_str());
        self
    }

    /// Pop an element from the path
    #[inline]
    pub fn pop(&mut self) -> &Self {
        self.0.pop();
        self
    }

    /// Lock the path into a non-mutable one
    #[inline]
    pub fn to_path(&self) -> Path {
        Path(self.0.clone().into_boxed_slice())
    }
}

impl fmt::Display for MutPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        path_fmt(&self.0, f)
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        path_fmt(&self.0, f)
    }
}

/// Shared `Display` implementation for `Path` and `MutPath`
fn path_fmt(path: &[Str], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if let Some(first) = path.first() {
        f.write_str(first)?;
        for e in &path[1..] {
            f.write_char('/')?;
            f.write_str(e)?;
        }
    }
    Ok(())
}

impl serde::Serialize for MutPath {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> serde::Deserialize<'de> for MutPath {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_string(PathVisitor)
    }
}

impl serde::Serialize for Path {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> serde::Deserialize<'de> for Path {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer
            .deserialize_string(PathVisitor)
            .map(|path| path.to_path())
    }
}

/// Common visitor for paths
struct PathVisitor;

impl<'de> serde::de::Visitor<'de> for PathVisitor {
    type Value = MutPath;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Path of identifier separated by `/`")
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        Ok(MutPath(
            v.split('/')
                .map(|e| e.to_string().into_boxed_str())
                .collect(),
        ))
    }
}
