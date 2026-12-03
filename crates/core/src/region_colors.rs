//! The colours regions are drawn in, chosen by the start of their name ("Verse 2" is a
//! "Verse"). One list per server, shared by all its clients.

/// At most this many terms.
pub const MAX_REGION_COLORS: usize = 64;
/// A term has at most this many characters.
pub const MAX_REGION_TERM_CHARS: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvalidRegionColors {
    #[error("a term must not be empty")]
    EmptyTerm,
    #[error("a term must have at most {MAX_REGION_TERM_CHARS} characters")]
    TermTooLong,
    #[error("a colour must be a 24-bit RGB value")]
    ColorOutOfRange,
    #[error("a term is listed twice")]
    DuplicateTerm,
    #[error("at most {MAX_REGION_COLORS} terms")]
    TooMany,
}

/// One term and the colour of the regions whose name starts with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionColor {
    term: String,
    rgb: u32,
}

impl RegionColor {
    /// `rgb` is `0xRRGGBB`; the term is trimmed.
    pub fn new(term: &str, rgb: u32) -> Result<Self, InvalidRegionColors> {
        let term = term.trim();
        if term.is_empty() {
            return Err(InvalidRegionColors::EmptyTerm);
        }
        if term.chars().count() > MAX_REGION_TERM_CHARS {
            return Err(InvalidRegionColors::TermTooLong);
        }
        if rgb > 0x00FF_FFFF {
            return Err(InvalidRegionColors::ColorOutOfRange);
        }
        Ok(Self {
            term: term.to_owned(),
            rgb,
        })
    }

    pub fn term(&self) -> &str {
        &self.term
    }

    pub const fn rgb(&self) -> u32 {
        self.rgb
    }
}

/// The terms in the order they are tried; the first that matches a name wins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionColors(Vec<RegionColor>);

impl RegionColors {
    /// Refuses a term listed twice (ignoring case) and more than [`MAX_REGION_COLORS`].
    pub fn new(entries: Vec<RegionColor>) -> Result<Self, InvalidRegionColors> {
        if entries.len() > MAX_REGION_COLORS {
            return Err(InvalidRegionColors::TooMany);
        }
        for (index, entry) in entries.iter().enumerate() {
            let term = entry.term.to_lowercase();
            if entries[..index]
                .iter()
                .any(|earlier| earlier.term.to_lowercase() == term)
            {
                return Err(InvalidRegionColors::DuplicateTerm);
            }
        }
        Ok(Self(entries))
    }

    /// The names the creation of regions from the song structure gives, each with a colour
    /// of its own; what a server has before anybody changes the list.
    pub fn standard() -> Self {
        Self(
            [
                ("Intro", 0x60A5FA),
                ("Verse", 0x34D399),
                ("Chorus", 0xF472B6),
                ("Bridge", 0xA78BFA),
                ("Break", 0x94A3B8),
                ("Inst", 0x2DD4BF),
                ("Solo", 0xFACC15),
                ("Outro", 0x818CF8),
            ]
            .into_iter()
            .map(|(term, rgb)| RegionColor {
                term: term.to_owned(),
                rgb,
            })
            .collect(),
        )
    }

    pub fn entries(&self) -> &[RegionColor] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_are_trimmed_and_checked() {
        assert_eq!(RegionColor::new(" Verse ", 1).unwrap().term(), "Verse");
        assert_eq!(
            RegionColor::new(" ", 1),
            Err(InvalidRegionColors::EmptyTerm)
        );
        assert_eq!(
            RegionColor::new(&"x".repeat(MAX_REGION_TERM_CHARS + 1), 1),
            Err(InvalidRegionColors::TermTooLong)
        );
        assert_eq!(
            RegionColor::new("Verse", 0x0100_0000),
            Err(InvalidRegionColors::ColorOutOfRange)
        );
    }

    #[test]
    fn a_term_is_listed_once_whatever_its_case() {
        let entries = vec![
            RegionColor::new("Verse", 1).unwrap(),
            RegionColor::new("verse", 2).unwrap(),
        ];
        assert_eq!(
            RegionColors::new(entries),
            Err(InvalidRegionColors::DuplicateTerm)
        );
    }

    #[test]
    fn the_list_is_limited() {
        let entries = (0..=MAX_REGION_COLORS)
            .map(|index| RegionColor::new(&format!("T{index}"), 0).unwrap())
            .collect();
        assert_eq!(
            RegionColors::new(entries),
            Err(InvalidRegionColors::TooMany)
        );
    }

    #[test]
    fn the_standard_list_is_valid() {
        let standard = RegionColors::standard();
        assert_eq!(RegionColors::new(standard.entries().to_vec()), Ok(standard));
    }
}
