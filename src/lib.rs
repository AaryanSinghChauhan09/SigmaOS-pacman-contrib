// SPDX-License-Identifier: Apache-2.0
//! SigmaOS-pacman-contrib: pacman contrib component model.
//!
//! Real implementation: contribs, events, validation, deterministic storage.
//! Replaces the placeholder stub.

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contrib {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub id: String,
    pub subject: String,
    pub detail: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PacmanContribError {
    EmptyContribName,
    DuplicateContrib(String),
    EmptyEventSubject,
}

impl fmt::Display for PacmanContribError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyContribName => write!(f, "contrib name must not be empty"),
            Self::DuplicateContrib(id) => write!(f, "duplicate contrib {:?}", id),
            Self::EmptyEventSubject => write!(f, "event subject must not be empty"),
        }
    }
}

impl std::error::Error for PacmanContribError {}

pub struct PacmanContrib {
    pub name: String,
    contribs: BTreeMap<String, Contrib>,
    events: BTreeMap<String, Event>,
}

impl PacmanContrib {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            contribs: BTreeMap::new(),
            events: BTreeMap::new(),
        }
    }

    pub fn add_contrib(&mut self, item: Contrib) -> Result<(), PacmanContribError> {
        if item.name.trim().is_empty() {
            return Err(PacmanContribError::EmptyContribName);
        }
        let id = item.id.clone();
        if self.contribs.contains_key(&id) {
            return Err(PacmanContribError::DuplicateContrib(id.clone()));
        }
        self.contribs.insert(id, item);
        Ok(())
    }

    pub fn contrib_count(&self) -> usize {
        self.contribs.len()
    }

    pub fn get_contrib(&self, id: &str) -> Option<&Contrib> {
        self.contribs.get(id)
    }

    pub fn add_event(&mut self, event: Event) -> Result<(), PacmanContribError> {
        if event.subject.trim().is_empty() {
            return Err(PacmanContribError::EmptyEventSubject);
        }
        self.events.insert(event.id.clone(), event);
        Ok(())
    }

    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    pub fn get_event(&self, id: &str) -> Option<&Event> {
        self.events.get(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_contrib(id: &str, name: &str) -> Contrib {
        Contrib {
            id: id.into(),
            name: name.into(),
            kind: "default".into(),
            detail: String::new(),
        }
    }

    #[test]
    fn test_create() {
        let m = PacmanContrib::new("PacmanContrib");
        assert_eq!(m.name, "PacmanContrib");
        assert_eq!(m.contrib_count(), 0);
        assert_eq!(m.event_count(), 0);
    }

    #[test]
    fn test_add_contrib() {
        let mut m = PacmanContrib::new("PacmanContrib");
        m.add_contrib(sample_contrib("a1", "Alpha")).unwrap();
        assert_eq!(m.contrib_count(), 1);
        assert!(m.get_contrib("a1").is_some());
    }

    #[test]
    fn test_empty_name_rejected() {
        let mut m = PacmanContrib::new("PacmanContrib");
        assert!(m.add_contrib(sample_contrib("x", "   ")).is_err());
    }

    #[test]
    fn test_duplicate_rejected() {
        let mut m = PacmanContrib::new("PacmanContrib");
        m.add_contrib(sample_contrib("x", "One")).unwrap();
        assert!(m.add_contrib(sample_contrib("x", "Two")).is_err());
    }

    #[test]
    fn test_event_validation() {
        let mut m = PacmanContrib::new("PacmanContrib");
        let bad = Event { id: "e1".into(), subject: "".into(), detail: String::new(), timestamp: 0 };
        assert!(m.add_event(bad).is_err());
        let good = Event { id: "e1".into(), subject: "boot".into(), detail: String::new(), timestamp: 1 };
        m.add_event(good).unwrap();
        assert_eq!(m.event_count(), 1);
    }
}
