//! A title's used-car lots: a fixed rotation, one lot
//! shown for a number of GT Mode days. GT2's is the disc's `.usedcar` (ID [`GT2_ID`], in the volume's `base.ovf`).

use crate::format::codec::Codec;

/// The content ID of GT2's lots.
pub const GT2_ID: &str = "gt2-used-lots";

/// A title's used-car lots.
#[derive(Codec, Clone, Debug, Default, PartialEq, Eq)]
pub struct UsedLots {
    /// GT Mode days one lot stays (GT2: 10).
    pub days_per_lot: u16,
    /// The cars the lots name, sorted by content ID.
    pub cars: Vec<UsedLotCar>,
    /// The lots in rotation order (GT2: 60): lot `(day / days_per_lot) % lots.len()` is shown, in the title's order.
    pub lots: Vec<Vec<UsedRow>>,
}

/// One car the lots name.
#[derive(Codec, Clone, Debug, PartialEq, Eq)]
pub struct UsedLotCar {
    /// Its content ID (`gt2-q2mon`).
    pub car: String,
    /// The regions it is not sold in, as the title flags them (GT2: 1 Japan, 2 US, 4 other PAL, 8 PAL English).
    pub hidden: u8,
}

/// One used car of a lot.
#[derive(Codec, Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsedRow {
    /// The car (an index into [`UsedLots::cars`]).
    pub car: u16,
    /// The used price, credits.
    pub price: u32,
    /// Its paint (an index into the car's `Car.visual.paints`).
    pub paint: u8,
}

impl UsedLots {
    /// The lot shown on GT Mode day `day`: its place in the rotation (None: no lots).
    pub fn lot_of(&self, day: u32) -> Option<usize> {
        let n = u32::try_from(self.lots.len()).ok().filter(|n| *n > 0)?;
        usize::try_from(day / u32::from(self.days_per_lot.max(1)) % n).ok()
    }

    /// Days until the next lot, from GT Mode day `day` (1 to `days_per_lot`).
    pub fn days_left(&self, day: u32) -> u32 {
        let d = u32::from(self.days_per_lot.max(1));
        d - day % d
    }
}

#[cfg(test)]
mod tests;
