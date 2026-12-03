//! The colours of regions by the start of their name: the endpoint and what it exchanges.

use serde::{Deserialize, Serialize};
use veltrunox_core::{InvalidRegionColors, RegionColor, RegionColors};

/// The list (`GET` for everybody, `PUT` for those who manage recordings; `RegionColorsDto`).
pub const REGION_COLORS_PATH: &str = "/api/v1/region-colors";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionColorsDto {
    /// In the order they are tried; the first term a region's name starts with wins.
    pub colors: Vec<RegionColorDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionColorDto {
    pub term: String,
    /// `#RRGGBB`.
    pub color: String,
}

pub fn region_colors_to_dto(colors: &RegionColors) -> RegionColorsDto {
    RegionColorsDto {
        colors: colors
            .entries()
            .iter()
            .map(|entry| RegionColorDto {
                term: entry.term().to_owned(),
                color: format!("#{:06X}", entry.rgb()),
            })
            .collect(),
    }
}

pub fn region_colors_from_dto(dto: &RegionColorsDto) -> Result<RegionColors, InvalidRegionColors> {
    let entries = dto
        .colors
        .iter()
        .map(|entry| RegionColor::new(&entry.term, rgb_of(&entry.color)?))
        .collect::<Result<Vec<_>, _>>()?;
    RegionColors::new(entries)
}

fn rgb_of(text: &str) -> Result<u32, InvalidRegionColors> {
    text.strip_prefix('#')
        .filter(|digits| digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .ok_or(InvalidRegionColors::ColorOutOfRange)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_round_trips_through_its_wire_form() {
        let standard = RegionColors::standard();
        let dto = region_colors_to_dto(&standard);
        assert_eq!(dto.colors[0].color, "#60A5FA");
        assert_eq!(region_colors_from_dto(&dto), Ok(standard));
    }

    #[test]
    fn a_colour_must_be_six_hex_digits() {
        for color in ["60A5FA", "#60A5F", "#60A5FAA", "#GGGGGG", "#+0A5FA"] {
            let dto = RegionColorsDto {
                colors: vec![RegionColorDto {
                    term: "Verse".into(),
                    color: color.into(),
                }],
            };
            assert_eq!(
                region_colors_from_dto(&dto),
                Err(InvalidRegionColors::ColorOutOfRange),
                "{color}"
            );
        }
    }
}
