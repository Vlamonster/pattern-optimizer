use std::fmt::{Display, Formatter};

use itertools::Itertools;
use serde::Deserialize;

use crate::error::Error;
use crate::request::GorgeUpgrades;

/// Represents the configuration of a machine, as written in machines.lua.
#[derive(Deserialize, Debug)]
pub struct MachineConfiguration {
    /// Which machine this is, e.g. "Industrial Extrusion Machine".
    #[serde(rename = "id")]
    pub id: String,

    /// The machine is an old controller that GTNH 2.9 replaced (often under the same name).
    #[serde(rename = "legacy", default)]
    pub legacy: bool,

    /// The recipe maps (NEI tabs) the machine processes.
    #[serde(rename = "recipes")]
    pub recipes: Vec<String>,

    /// Voltage of the energy hatches (e.g. 2048 for EV).
    #[serde(rename = "voltage")]
    pub voltage: Option<u64>,

    /// Total working amperage of the energy hatches. Defaults to 1 for a single hatch and 2 per hatch otherwise.
    #[serde(rename = "amperage")]
    pub amperage: Option<u64>,

    /// Number of energy hatches. GregTech derives most parallel counts from the sum of their voltages.
    #[serde(rename = "hatches")]
    pub hatches: Option<u64>,

    /// Old way to give the power: total EU/t. Used as `voltage` with 1A when `voltage` is not given.
    #[serde(rename = "energyUsage", default)]
    pub energy_usage: u64,

    /// Overrides the machine's parallel count: `parallelsOffset + parallelsPerTier * voltage tier`.
    #[serde(rename = "parallelsOffset")]
    pub parallels_offset: Option<u64>,

    /// See `parallelsOffset`.
    #[serde(rename = "parallelsPerTier")]
    pub parallels_per_tier: Option<u64>,

    /// Overrides the machine's speed, e.g. 3.5 for 350%.
    #[serde(rename = "speedModifier")]
    pub speed_modifier: Option<f64>,

    /// Overrides the machine's EU/t multiplier, e.g. 0.8 for 80%.
    #[serde(rename = "energyModifier")]
    pub energy_modifier: Option<f64>,

    /// The highest voltage tier the machine may overclock a recipe to.
    #[serde(rename = "maximumOverclockTier")]
    pub maximum_overclock_tier: Option<u64>,

    /// Machine specific tier: macerator upgrade, coke oven casing, magnet, sawblade, piston, assembler casing...
    #[serde(rename = "tier", default = "one")]
    pub tier: u64,

    /// The expansion width of the machine (e.g. Fluid Shaper, Industrial Coke Oven).
    #[serde(rename = "width", default)]
    pub width: u64,

    /// The expansion height of the machine (e.g. Neutron Activator, Mega Distillation Tower).
    #[serde(rename = "height", default)]
    pub height: u64,

    /// The tier of solenoids used in the machine (MV = 2).
    #[serde(rename = "solenoidTier", default = "one")]
    pub solenoid_tier: u64,

    /// The tier of coils used in the machine (Cupronickel = 1).
    #[serde(rename = "coilTier", default = "one")]
    pub coil_tier: u64,

    /// The amperage of the laser source hatch (Hyper-Intensity Laser Engraver).
    #[serde(rename = "laserAmperage", default = "laser_amperage")]
    pub laser_amperage: u64,

    /// The voltage tier of the laser source hatch (Hyper-Intensity Laser Engraver); unlimited when absent.
    #[serde(rename = "laserTier")]
    pub laser_tier: Option<u64>,

    /// The tier of the machine casings (Precise Auto-Assembler); limits the voltage. Unlimited when absent.
    #[serde(rename = "machineCasingTier")]
    pub machine_casing_tier: Option<u64>,

    /// The tier of (fluid) pipe casing used in the machine (Bronze = 1).
    #[serde(rename = "pipeCasingTier", default = "one")]
    pub pipe_casing_tier: u64,

    /// The tier of item pipe casing used in the machine (Tin = 1).
    #[serde(rename = "itemPipeCasingTier", default = "one")]
    pub item_pipe_casing_tier: u64,

    /// The tier of glass used in the machine.
    #[serde(rename = "glassTier", default = "one")]
    pub glass_tier: u64,

    /// Item slots the input bus offers the pattern; no limit when absent.
    #[serde(rename = "inputSlots")]
    pub input_slots: Option<u64>,

    /// Capacity of an input hatch in L, per fluid; no limit when absent.
    #[serde(rename = "fluidCapacity")]
    pub fluid_capacity: Option<u64>,

    /// Optional upgrade configuration (Forge of the Gods).
    #[serde(rename = "upgrades", default)]
    pub upgrades: GorgeUpgrades,

    /// The dynamic transfer rate value for the machine (Forge of the Gods).
    #[serde(rename = "dtr", default)]
    pub dtr: u64,

    /// The number of rings the machine has (Forge of the Gods).
    #[serde(rename = "rings", default = "one")]
    pub rings: u64,
}

/// The energy supply of a machine.
#[derive(Debug, Clone, Copy)]
pub struct Power {
    /// Voltage of one hatch (`getAverageInputVoltage`).
    pub voltage: u64,
    /// Total working amperage (`getMaxInputAmps`).
    pub amperage: u64,
    /// Sum of the hatch voltages (`getMaxInputVoltage`); most parallels scale with its tier.
    pub voltage_sum: u64,
    /// Number of energy hatches.
    pub hatches: u64,
    /// The amperage was set in machines.lua: multi-amp hatches, which GregTech treats as exotic.
    pub multi_amp: bool,
}

impl Power {
    /// The amperage the hatches can take: 2A per regular hatch, or the configured amperage of multi-amp hatches.
    pub fn max_amperage(&self) -> u64 {
        if self.multi_amp {
            self.amperage
        } else {
            2 * self.hatches
        }
    }

    /// The total EU/t of all hatches (`getMaxInputEu`).
    pub fn total(&self) -> u64 {
        self.voltage.saturating_mul(self.max_amperage())
    }
}

impl MachineConfiguration {
    pub fn power(&self) -> Result<Power, Error> {
        if let Some(voltage) = self.voltage {
            let hatches = self.hatches.unwrap_or(1);
            if voltage == 0 || hatches == 0 {
                return Err(Error::InvalidConfiguration(format!(
                    "{}: voltage and hatches must be above 0",
                    self.id
                )));
            }
            let amperage = self
                .amperage
                .unwrap_or(if hatches == 1 { 1 } else { 2 * hatches });
            Ok(Power {
                voltage,
                amperage,
                voltage_sum: voltage * hatches,
                hatches,
                multi_amp: self.amperage.is_some(),
            })
        } else if self.energy_usage > 0 {
            Ok(Power {
                voltage: self.energy_usage,
                amperage: 1,
                voltage_sum: self.energy_usage,
                hatches: 1,
                multi_amp: false,
            })
        } else {
            Err(Error::InvalidConfiguration(format!(
                "{}: set voltage (and amperage) in machines.lua",
                self.id
            )))
        }
    }
}

fn one() -> u64 {
    1
}

fn laser_amperage() -> u64 {
    256
}

fn optional(value: Option<impl ToString>) -> String {
    value.map_or("Default".into(), |value| value.to_string())
}

impl Display for MachineConfiguration {
    #[rustfmt::skip]
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "  ID:                       {}", self.id)?;
        writeln!(f, "  Legacy:                   {}", self.legacy)?;
        writeln!(f, "  Recipes:                  {}", self.recipes.iter().join(", "))?;
        writeln!(f, "  Voltage:                  {}", optional(self.voltage))?;
        writeln!(f, "  Amperage:                 {}", optional(self.amperage))?;
        writeln!(f, "  Hatches:                  {}", optional(self.hatches))?;
        writeln!(f, "  Energy Usage:             {} EU/t", self.energy_usage)?;
        writeln!(f, "  Parallels Offset:         {}", optional(self.parallels_offset))?;
        writeln!(f, "  Parallels Per Tier:       {}", optional(self.parallels_per_tier))?;
        writeln!(f, "  Speed Modifier:           {}", optional(self.speed_modifier))?;
        writeln!(f, "  Energy Modifier:          {}", optional(self.energy_modifier))?;
        writeln!(f, "  Maximum Overclock Tier:   {}", optional(self.maximum_overclock_tier))?;
        writeln!(f, "  Tier:                     {}", self.tier)?;
        writeln!(f, "  Width:                    {}", self.width)?;
        writeln!(f, "  Height:                   {}", self.height)?;
        writeln!(f, "  Solenoid Tier:            {}", self.solenoid_tier)?;
        writeln!(f, "  Coil Tier:                {}", self.coil_tier)?;
        writeln!(f, "  Laser Amperage:           {}", self.laser_amperage)?;
        writeln!(f, "  Laser Tier:               {}", optional(self.laser_tier))?;
        writeln!(f, "  Machine Casing Tier:      {}", optional(self.machine_casing_tier))?;
        writeln!(f, "  Pipe Casing Tier:         {}", self.pipe_casing_tier)?;
        writeln!(f, "  Item Pipe Casing Tier:    {}", self.item_pipe_casing_tier)?;
        writeln!(f, "  Glass Tier:               {}", self.glass_tier)?;
        writeln!(f, "  Input Slots:              {}", optional(self.input_slots))?;
        writeln!(f, "  Fluid Capacity:           {}", optional(self.fluid_capacity))?;
        writeln!(f, "  DTR:                      {}", self.dtr)?;
        writeln!(f, "  Rings:                    {}", self.rings)
    }
}
