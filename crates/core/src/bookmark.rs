//! Bookmarks of a recording: labels (a point in time) and regions (a span).

use crate::units::{InvalidValue, Millis, TimeRange};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BookmarkId(u64);

impl BookmarkId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

/// Per-record counter for optimistic concurrency: a write names the version it saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version(u64);

impl Version {
    pub const FIRST: Self = Self(1);

    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn value(self) -> u64 {
        self.0
    }

    pub fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

/// A non-empty, trimmed bookmark name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookmarkName(String);

impl BookmarkName {
    pub fn new(text: &str) -> Result<Self, InvalidValue> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(InvalidValue::EmptyName);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The identity of a label or region across servers (ADR-019). The id and version of a
/// bookmark belong to one server; the `uid` is made when the bookmark is made, stays when it
/// is edited, moved or exported, and is the same on every server that has it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Uid(String);

impl Uid {
    pub const MAX_CHARS: usize = 64;

    /// One to 64 ASCII letters, digits, `-` or `_`.
    pub fn new(text: &str) -> Result<Self, InvalidValue> {
        let valid = !text.is_empty()
            && text.len() <= Self::MAX_CHARS
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
        if valid {
            Ok(Self(text.to_owned()))
        } else {
            Err(InvalidValue::InvalidUid)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub id: BookmarkId,
    pub uid: Uid,
    pub name: BookmarkName,
    pub position: Millis,
    pub version: Version,
}

/// Regions may overlap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub id: BookmarkId,
    pub uid: Uid,
    pub name: BookmarkName,
    pub range: TimeRange,
    pub version: Version,
}

/// All bookmarks of one recording, ordered by position.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bookmarks {
    pub labels: Vec<Label>,
    pub regions: Vec<Region>,
}

/// A label that is not stored yet. With a `uid` it is the label that has it elsewhere; without
/// one it is a new label and gets one when it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewLabel {
    pub uid: Option<Uid>,
    pub name: BookmarkName,
    pub position: Millis,
}

/// A region that is not stored yet; see `NewLabel` for the `uid`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRegion {
    pub uid: Option<Uid>,
    pub name: BookmarkName,
    pub range: TimeRange,
}

/// The complete set of bookmarks a recording is to have; it replaces what is stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewBookmarks {
    pub labels: Vec<NewLabel>,
    pub regions: Vec<NewRegion>,
}

/// Points at one entry of a set of bookmarks by its index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryRef {
    Label(usize),
    Region(usize),
}

impl NewBookmarks {
    /// The entries that lie outside a recording of `length`: a label past its end, a region
    /// ending after it.
    pub fn entries_outside(&self, length: Millis) -> Vec<EntryRef> {
        let labels = self
            .labels
            .iter()
            .enumerate()
            .filter(|(_, label)| label.position > length)
            .map(|(index, _)| EntryRef::Label(index));
        let regions = self
            .regions
            .iter()
            .enumerate()
            .filter(|(_, region)| region.range.end() > length)
            .map(|(index, _)| EntryRef::Region(index));
        labels.chain(regions).collect()
    }

    /// No `uid` may name two entries of the set, labels and regions together.
    pub fn check_unique_uids(&self) -> Result<(), InvalidValue> {
        let mut seen = std::collections::HashSet::new();
        let uids = self
            .labels
            .iter()
            .filter_map(|label| label.uid.as_ref())
            .chain(self.regions.iter().filter_map(|region| region.uid.as_ref()));
        for uid in uids {
            if !seen.insert(uid) {
                return Err(InvalidValue::DuplicateUid);
            }
        }
        Ok(())
    }

    /// Every label must lie inside the recording and every region must end within it.
    pub fn check_within(&self, length: Millis) -> Result<(), InvalidValue> {
        if self.entries_outside(length).is_empty() {
            Ok(())
        } else {
            Err(InvalidValue::OutsideRecording)
        }
    }
}

/// Outcome of a write whose expected version did not match the stored one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionConflict {
    pub current: Version,
}

/// Decides whether a write that saw `expected` may replace a record at `current`.
pub fn check_version(current: Version, expected: Version) -> Result<Version, VersionConflict> {
    if current == expected {
        Ok(current.next())
    } else {
        Err(VersionConflict { current })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_version_advances() {
        assert_eq!(
            check_version(Version::new(3), Version::new(3)),
            Ok(Version::new(4))
        );
    }

    #[test]
    fn stale_version_is_a_conflict_that_names_the_current_one() {
        assert_eq!(
            check_version(Version::new(4), Version::new(3)),
            Err(VersionConflict {
                current: Version::new(4)
            })
        );
    }

    #[test]
    fn a_uid_is_a_short_word_of_safe_characters() {
        assert!(Uid::new("0a1b2c3d4e5f60718293a4b5c6d7e8f9").is_ok());
        assert!(Uid::new("label_1-b").is_ok());
        for bad in ["", "a b", "a/b", "ä", &"x".repeat(65)] {
            assert_eq!(Uid::new(bad), Err(InvalidValue::InvalidUid), "{bad:?}");
        }
    }

    #[test]
    fn a_uid_may_not_name_two_entries_of_a_set() {
        let uid = Uid::new("same").unwrap();
        let mut bookmarks = set(1, 2);
        assert_eq!(bookmarks.check_unique_uids(), Ok(()));
        bookmarks.labels[0].uid = Some(uid.clone());
        assert_eq!(bookmarks.check_unique_uids(), Ok(()));
        bookmarks.regions[0].uid = Some(uid);
        assert_eq!(
            bookmarks.check_unique_uids(),
            Err(InvalidValue::DuplicateUid)
        );
    }

    fn set(label_at: u64, region_end: u64) -> NewBookmarks {
        NewBookmarks {
            labels: vec![NewLabel {
                uid: None,
                name: BookmarkName::new("A").unwrap(),
                position: Millis::new(label_at),
            }],
            regions: vec![NewRegion {
                uid: None,
                name: BookmarkName::new("B").unwrap(),
                range: TimeRange::new(Millis::new(0), Millis::new(region_end)).unwrap(),
            }],
        }
    }

    #[test]
    fn bookmarks_up_to_the_end_of_the_recording_are_inside() {
        assert_eq!(set(1_000, 1_000).check_within(Millis::new(1_000)), Ok(()));
    }

    #[test]
    fn a_label_or_a_region_past_the_end_is_refused() {
        let length = Millis::new(1_000);
        assert_eq!(
            set(1_001, 500).check_within(length),
            Err(InvalidValue::OutsideRecording)
        );
        assert_eq!(
            set(500, 1_001).check_within(length),
            Err(InvalidValue::OutsideRecording)
        );
    }

    #[test]
    fn name_is_trimmed_and_must_not_be_blank() {
        assert_eq!(BookmarkName::new(" Chorus ").unwrap().as_str(), "Chorus");
        assert_eq!(BookmarkName::new("  "), Err(InvalidValue::EmptyName));
    }
}
