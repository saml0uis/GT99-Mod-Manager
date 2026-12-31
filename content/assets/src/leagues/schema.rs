//! The schemas of the files in `assets/leagues/`, as the YAML reader fills them. Every type refuses unknown fields.

use serde::Deserialize;
use serde::de::{Deserializer, IgnoredAny, Visitor};

use crate::insert::Ordered;
use crate::yaml::Spanned;

/// `league.yaml`: what a league is. Its pages, values and disc events are the other files of its folder.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LeagueFile {
    pub(super) version: Spanned<u32>,
    pub(super) id: Spanned<String>,
    pub(super) name: Spanned<String>,
    pub(super) physics: Spanned<String>,
}

/// `page.yaml`: a page's name. `values` is read as a layer of its own ([`crate::layers`]).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PageFile {
    pub(super) version: Spanned<u32>,
    pub(super) name: Spanned<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub(super) values: Option<IgnoredAny>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PlacedYaml {
    pub(super) id: Spanned<String>,
    pub(super) reason: Spanned<String>,
}

/// `discs.yaml`: the disc events a league holds.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DiscsFile {
    pub(super) version: Spanned<u32>,
    #[serde(default)]
    pub(super) licenses: Vec<Spanned<String>>,
    #[serde(default)]
    pub(super) events: Vec<PlacedYaml>,
    #[serde(default)]
    pub(super) kinds: Vec<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GroupsFile {
    pub(super) version: Spanned<u32>,
    pub(super) groups: Ordered<Vec<Spanned<String>>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TagYaml {
    pub(super) tags: Spanned<Vec<String>>,
    pub(super) words: Spanned<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TagsFile {
    pub(super) version: Spanned<u32>,
    pub(super) tags: Vec<TagYaml>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub(super) enum FormatYaml {
    Single,
    Series,
    Endurance,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub(super) enum CompleteYaml {
    AllWon,
    AllFinished,
    AnyWon,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub(super) enum LeaveYaml {
    Resume,
    Forfeit,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub(super) enum NeedYaml {
    Prize,
    Wet,
}

/// A figure's least and greatest value; either may be left out.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Range {
    #[serde(default)]
    pub(super) min: Option<u32>,
    #[serde(default)]
    pub(super) max: Option<u32>,
}

/// What an entry rule allows of one part kind: `none`, `any`, or the highest stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PartLimit {
    None,
    Any,
    Stage(u8),
}

impl<'de> Deserialize<'de> for PartLimit {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Limit;
        impl Visitor<'_> for Limit {
            type Value = PartLimit;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("`none`, `any` or the highest stage (a whole number from 1)")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<PartLimit, E> {
                match v {
                    "none" => Ok(PartLimit::None),
                    "any" => Ok(PartLimit::Any),
                    _ => Err(E::invalid_value(serde::de::Unexpected::Str(v), &self)),
                }
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<PartLimit, E> {
                match u8::try_from(v) {
                    Ok(n) if n > 0 => Ok(PartLimit::Stage(n)),
                    _ => Err(E::invalid_value(serde::de::Unexpected::Unsigned(v), &self)),
                }
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<PartLimit, E> {
                match u64::try_from(v) {
                    Ok(n) => self.visit_u64(n),
                    Err(_) => Err(E::invalid_value(serde::de::Unexpected::Signed(v), &self)),
                }
            }
        }
        d.deserialize_any(Limit)
    }
}

/// The entry rules of an event: `entry` for the car as raced, `stock` for the car as bought.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EntryYaml {
    #[serde(default)]
    pub(super) power_hp: Option<Spanned<Range>>,
    #[serde(default)]
    pub(super) torque_nm: Option<Spanned<Range>>,
    #[serde(default)]
    pub(super) weight_kg: Option<Spanned<Range>>,
    #[serde(default)]
    pub(super) hp_per_tonne: Option<Spanned<Range>>,
    #[serde(default)]
    pub(super) displacement_cc: Option<Spanned<Range>>,
    #[serde(default)]
    pub(super) length_mm: Option<Spanned<Range>>,
    #[serde(default)]
    pub(super) year: Option<Spanned<Range>>,
    #[serde(default)]
    pub(super) drivetrain: Option<Spanned<String>>,
    #[serde(default)]
    pub(super) aspiration: Option<Spanned<String>>,
    #[serde(default)]
    pub(super) car_kind: Option<Spanned<String>>,
    #[serde(default)]
    pub(super) countries: Option<Spanned<Vec<String>>>,
    #[serde(default)]
    pub(super) makers: Option<Spanned<Vec<String>>>,
    #[serde(default)]
    pub(super) tags: Option<Spanned<Vec<String>>>,
    #[serde(default)]
    pub(super) not_tags: Option<Spanned<Vec<String>>>,
    #[serde(default)]
    pub(super) cars: Option<Spanned<Vec<String>>>,
    #[serde(default)]
    pub(super) tires: Option<Spanned<String>>,
    #[serde(default)]
    pub(super) tires_max: Option<Spanned<String>>,
    #[serde(default)]
    pub(super) tuning: Option<Spanned<String>>,
    #[serde(default)]
    pub(super) parts: Option<Spanned<Ordered<PartLimit>>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OpponentsYaml {
    #[serde(default)]
    pub(super) level: Option<Spanned<String>>,
    #[serde(default)]
    pub(super) pace_s: Option<Spanned<[f64; 2]>>,
    #[serde(default)]
    pub(super) grid: Option<Spanned<u32>>,
    #[serde(default)]
    pub(super) apart: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RaceYaml {
    #[serde(default)]
    pub(super) laps: Option<Spanned<u32>>,
    #[serde(default)]
    pub(super) minutes: Option<Spanned<u32>>,
    pub(super) courses: Spanned<Vec<Spanned<String>>>,
    #[serde(default)]
    pub(super) stand_in_laps: Ordered<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PrizeYaml {
    pub(super) cars: Spanned<Vec<Spanned<String>>>,
    #[serde(default)]
    pub(super) when: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RivalsNotYaml {
    pub(super) tag: Spanned<String>,
    pub(super) courses: Spanned<Vec<Spanned<String>>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SeriesYaml {
    #[serde(default)]
    pub(super) same_car: Option<bool>,
    #[serde(default)]
    pub(super) tuning_between: Option<bool>,
    #[serde(default)]
    pub(super) leave: Option<LeaveYaml>,
}

/// An event: its own file over its page's and its league's values.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EventFile {
    pub(super) version: Spanned<u32>,
    pub(super) id: Spanned<String>,
    pub(super) name: Spanned<String>,
    #[serde(default)]
    pub(super) format: Option<Spanned<FormatYaml>>,
    #[serde(default)]
    pub(super) entry: EntryYaml,
    #[serde(default)]
    pub(super) stock: Option<Spanned<EntryYaml>>,
    #[serde(default)]
    pub(super) opponents: Option<OpponentsYaml>,
    #[serde(default)]
    pub(super) part_tier: Option<u32>,
    pub(super) races: Spanned<Vec<RaceYaml>>,
    pub(super) pays: Spanned<Vec<u32>>,
    #[serde(default)]
    pub(super) title_bonus: Option<Spanned<u32>>,
    #[serde(default)]
    pub(super) prize: Option<PrizeYaml>,
    #[serde(default)]
    pub(super) needs: Vec<Spanned<NeedYaml>>,
    #[serde(default)]
    pub(super) rivals_not: Option<RivalsNotYaml>,
    #[serde(default)]
    pub(super) complete: Option<Spanned<CompleteYaml>>,
    #[serde(default)]
    pub(super) points: Option<Spanned<Vec<u32>>>,
    #[serde(default)]
    pub(super) series: Option<Spanned<SeriesYaml>>,
}
