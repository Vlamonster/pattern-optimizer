//! Bounds on what a request may contain, so no value can overflow the arithmetic and no request can make the server
//! do unbounded work.

use crate::{
    error::Error,
    request::{MachineConfiguration, OptimizationRequest},
};

/// Pattern entries per side; AE2 patterns hold at most 512 (OpenComputers refuses higher indices).
const MAX_PATTERN_ENTRIES: usize = 512;
/// Recipe maps a machine may list.
const MAX_RECIPE_MAPS: usize = 64;
/// One day.
const MAX_TICKS: u64 = 24 * 60 * 60 * 20;
/// Voltage tiers run from ULV (0) to MAX (14).
const MAX_TIER: u64 = 15;
/// Longest name accepted: versions, machine ids, recipe maps, item ids and labels.
const MAX_NAME: usize = 256;

fn name(what: &str, text: &str) -> Result<(), Error> {
    let length = text.chars().count();
    check(length <= MAX_NAME, || {
        format!("{what} is {length} characters long, at most {MAX_NAME} are allowed")
    })
}

fn check(ok: bool, what: impl FnOnce() -> String) -> Result<(), Error> {
    if ok {
        Ok(())
    } else {
        Err(Error::InvalidRequest(what()))
    }
}

fn at_most(name: &str, value: u64, max: u64) -> Result<(), Error> {
    check(value <= max, || {
        format!("{name} is {value}, at most {max} is allowed")
    })
}

fn optional_at_most(name: &str, value: Option<u64>, max: u64) -> Result<(), Error> {
    value.map_or(Ok(()), |value| at_most(name, value, max))
}

fn positive_finite(name: &str, value: Option<f64>, zero_allowed: bool) -> Result<(), Error> {
    let Some(value) = value else { return Ok(()) };
    let ok = value.is_finite() && value <= 1e6 && (value > 0.0 || (zero_allowed && value == 0.0));
    check(ok, || {
        format!(
            "{name} must be a {} number up to 1e6, not {value}",
            if zero_allowed {
                "non-negative"
            } else {
                "positive"
            }
        )
    })
}

impl OptimizationRequest {
    pub fn validate(&self) -> Result<(), Error> {
        at_most(
            "the number of pattern inputs",
            self.inputs.len() as u64,
            MAX_PATTERN_ENTRIES as u64,
        )?;
        at_most(
            "the number of pattern outputs",
            self.outputs.len() as u64,
            MAX_PATTERN_ENTRIES as u64,
        )?;
        at_most("ticks", self.ticks, MAX_TICKS)?;
        name("the version", &self.version)?;
        for entry in self.inputs.iter().chain(&self.outputs) {
            name("an item id", &entry.id)?;
            name("an item label", &entry.name)?;
            if let Some(fluid) = &entry.fluid_drop {
                name("a fluid name", &fluid.id)?;
                name("a fluid label", &fluid.localized_name)?;
            }
        }
        if let Some(multiplier) = self.multiplier {
            check(multiplier >= 1, || "multiplier must be at least 1".into())?;
            at_most("multiplier", multiplier, i32::MAX as u64)?;
        }
        self.machine.validate()
    }
}

impl MachineConfiguration {
    pub fn validate(&self) -> Result<(), Error> {
        at_most(
            "the number of recipe maps",
            self.recipes.len() as u64,
            MAX_RECIPE_MAPS as u64,
        )?;
        name("the machine id", &self.id)?;
        for map in &self.recipes {
            name("a recipe map", map)?;
        }
        optional_at_most("voltage", self.voltage, 1 << 40)?;
        at_most("energyUsage", self.energy_usage, 1 << 40)?;
        optional_at_most("hatches", self.hatches, 256)?;
        optional_at_most("amperage", self.amperage, 1 << 31)?;
        optional_at_most("parallelsOffset", self.parallels_offset, i32::MAX as u64)?;
        optional_at_most("parallelsPerTier", self.parallels_per_tier, 1 << 24)?;
        optional_at_most(
            "maximumOverclockTier",
            self.maximum_overclock_tier,
            MAX_TIER,
        )?;
        optional_at_most("laserTier", self.laser_tier, MAX_TIER)?;
        optional_at_most("machineCasingTier", self.machine_casing_tier, MAX_TIER)?;
        optional_at_most("inputSlots", self.input_slots, 1 << 20)?;
        for (name, value) in [
            ("tier", self.tier),
            ("solenoidTier", self.solenoid_tier),
            ("coilTier", self.coil_tier),
            ("pipeCasingTier", self.pipe_casing_tier),
            ("itemPipeCasingTier", self.item_pipe_casing_tier),
            ("glassTier", self.glass_tier),
        ] {
            at_most(name, value, MAX_TIER)?;
        }
        at_most("width", self.width, 64)?;
        at_most("height", self.height, 4096)?;
        at_most("laserAmperage", self.laser_amperage, 1 << 31)?;
        at_most("dtr", self.dtr, 1 << 20)?;
        at_most("rings", self.rings, 3)?;
        positive_finite("speedModifier", self.speed_modifier, false)?;
        positive_finite("energyModifier", self.energy_modifier, true)
    }
}
