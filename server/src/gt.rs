//! A port of the parts of GregTech's processing logic that decide parallels and overclocks.
//!
//! Follows GT5-Unofficial 5.09.54.277 (GTNH 2.9.2): `OverclockCalculator`, the parallel part of `ParallelHelper`
//! and `ProcessingLogic`. Batch mode, void protection and laser overclocks are not modelled.

use crate::error::Error;

/// Voltage of each tier, ULV (0) to MAX (14).
pub const V: [u64; 15] = [
    8,
    32,
    128,
    512,
    2_048,
    8_192,
    32_768,
    131_072,
    524_288,
    2_097_152,
    8_388_608,
    33_554_432,
    134_217_728,
    536_870_912,
    2_147_483_648,
];

/// Heat above the recipe's for one EU discount (`HEAT_DISCOUNT_THRESHOLD`).
pub const HEAT_DISCOUNT_THRESHOLD: i64 = 900;
/// Heat above the recipe's for one perfect overclock (`HEAT_OVERCLOCK_THRESHOLD`).
pub const HEAT_OVERCLOCK_THRESHOLD: i64 = 1800;

/// `GTUtility.getTier`: the lowest tier whose voltage is at least `voltage`.
pub fn tier(voltage: u64) -> i64 {
    if voltage > V[14] {
        return 15;
    }
    tier_extended(voltage)
}

/// `GTUtility.getTierExtended`: like [`tier`], without the cap at MAX.
pub fn tier_extended(voltage: u64) -> i64 {
    if voltage <= V[0] {
        return 0;
    }
    let ceil_log2 = 64 - i64::from((voltage - 1).leading_zeros());
    (ceil_log2 - 2) / 2
}

/// Heat of a coil, numbered as in machines.lua: Cupronickel = 1 (1801K), Kanthal = 2 (2701K), ...
pub fn coil_heat(coil: u64) -> i64 {
    if coil == 0 {
        0
    } else {
        1 + 900 * (coil as i64 + 1)
    }
}

fn log4(value: u64) -> i64 {
    if value <= 1 {
        0
    } else {
        (63 - i64::from(value.leading_zeros())) >> 1
    }
}

fn log4_ceil(value: u64) -> i64 {
    if value <= 1 {
        0
    } else {
        (65 - i64::from((value - 1).leading_zeros())) >> 1
    }
}

/// `OverclockCalculator.getTiersAbove`: how many tiers `power` is above `base`, or -1 when it is below.
fn tiers_above(power: f64, base: f64) -> i64 {
    if power < base {
        return -1;
    }
    let scaled_power = (power * 100.0).round() as u64;
    let scaled_base = ((base * 100.0).round() as u64).max(32 * 100);
    log4(scaled_power / scaled_base)
}

/// Everything about a machine that GregTech feeds into the processing logic for one recipe.
#[derive(Debug, Clone)]
pub struct Setup {
    /// `getMaxParallelRecipes`. GT always runs at least 1.
    pub max_parallel: u64,
    /// Voltage the logic sees (`setAvailableVoltage`).
    pub voltage: u64,
    /// Amperage the logic sees (`setAvailableAmperage`).
    pub amperage: u64,
    /// Whether amperage counts towards overclocks (true for almost every multiblock).
    pub amperage_oc: bool,
    /// Duration multiplier: `setSpeedBonus` / `setDurationModifier`. 0.5 means twice as fast.
    pub duration_modifier: f64,
    /// EU/t multiplier: `setEuModifier` / `setEUtDiscount`.
    pub eu_modifier: f64,
    /// Duration divisor per regular overclock: 2, or 4 for perfect overclocks.
    pub duration_decrease_per_oc: f64,
    /// Heat overclocks and discounts, for coil machines.
    pub heat: Option<Heat>,
    /// Limit on the number of overclocks.
    pub max_overclocks: Option<u64>,
    /// How many tiers above the machine's voltage a recipe may be; `None` is unlimited.
    pub max_tier_skips: Option<u32>,
    /// The machine does not overclock at all.
    pub no_overclock: bool,
    /// Replaces the recipe duration for the sub-tick parallel bonus (Neutron Activator).
    pub duration_under_one_tick: Option<f64>,
}

/// Heat parameters of a coil machine.
#[derive(Debug, Clone)]
pub struct Heat {
    pub machine: i64,
    pub recipe: i64,
    /// Perfect overclock for every 1800K of surplus.
    pub overclock: bool,
    /// 5% less EU/t for every 900K of surplus.
    pub discount: bool,
    /// Refuse recipes hotter than the machine.
    pub required: bool,
}

impl Setup {
    /// A machine with the default processing logic: `parallel` parallels, `speed` times as fast (GT tooltips show
    /// this as a percentage, e.g. 350%), and `eu` times the EU/t.
    pub fn new(max_parallel: u64, speed: f64, eu: f64, voltage: u64, amperage: u64) -> Self {
        Setup {
            max_parallel,
            voltage,
            amperage,
            amperage_oc: true,
            duration_modifier: 1.0 / speed,
            eu_modifier: eu,
            duration_decrease_per_oc: 2.0,
            heat: None,
            max_overclocks: None,
            max_tier_skips: Some(1),
            no_overclock: false,
            duration_under_one_tick: None,
        }
    }

    pub fn perfect(mut self) -> Self {
        self.duration_decrease_per_oc = 4.0;
        self
    }

    pub fn heat(mut self, heat: Heat) -> Self {
        self.heat = Some(heat);
        self
    }

    pub fn unlimited_tier_skips(mut self) -> Self {
        self.max_tier_skips = None;
        self
    }

    pub fn max_overclocks(mut self, overclocks: u64) -> Self {
        self.max_overclocks = Some(
            self.max_overclocks
                .map_or(overclocks, |current| current.min(overclocks)),
        );
        self
    }

    fn heat_surplus(&self) -> i64 {
        self.heat
            .as_ref()
            .map_or(0, |heat| (heat.machine - heat.recipe).max(0))
    }

    /// `calculateHeatDiscountMultiplier`.
    fn heat_discount_multiplier(&self) -> f64 {
        match &self.heat {
            Some(heat) if heat.discount => {
                0.95f64.powi((self.heat_surplus() / HEAT_DISCOUNT_THRESHOLD) as i32)
            }
            _ => 1.0,
        }
    }

    fn heat_overclocks(&self) -> i64 {
        match &self.heat {
            Some(heat) if heat.overclock => self.heat_surplus() / HEAT_OVERCLOCK_THRESHOLD,
            _ => 0,
        }
    }

    fn max_overclocks_i64(&self) -> i64 {
        self.max_overclocks.map_or(i64::MAX, |overclocks| {
            overclocks.min(i64::MAX as u64) as i64
        })
    }

    fn machine_power(&self, parallel: u64) -> f64 {
        let amperage = if self.amperage_oc {
            self.amperage
        } else {
            self.amperage.min(parallel)
        };
        self.voltage as f64 * amperage as f64
    }

    fn recipe_power(&self, recipe_eut: u64, parallel: u64) -> f64 {
        recipe_eut as f64 * parallel as f64 * self.eu_modifier * self.heat_discount_multiplier()
    }

    /// `calculateMultiplierUnderOneTick`: how many times the parallel grows when overclocks push the duration below
    /// one tick.
    fn multiplier_under_one_tick(&self, recipe_eut: u64, duration: f64, parallel: u64) -> f64 {
        if self.no_overclock || !(duration > 0.0 && duration.is_finite()) {
            return 1.0;
        }
        let recipe_power = self.recipe_power(recipe_eut, parallel);
        let machine_power = self.machine_power(parallel);
        let voltage_tier_recipe = log4_ceil(recipe_eut / 8).max(1);
        let voltage_tier_machine = log4_ceil(self.voltage / 8).max(1);
        let power_tiers_above = tiers_above(machine_power, recipe_power);
        let voltage_tiers_above = voltage_tier_machine - voltage_tier_recipe;

        let tiers = if self.amperage_oc {
            power_tiers_above
        } else {
            voltage_tiers_above
        };
        let overclocks = self.max_overclocks_i64().clamp(0, tiers.max(0));
        let heat_overclocks = self.heat_overclocks().min(overclocks);
        let regular_overclocks = overclocks - heat_overclocks;

        let duration_after_heat = duration / 4f64.powi(heat_overclocks as i32);
        let needed_heat = (duration.ln() / 4f64.ln()).ceil() as i64;
        let needed_regular =
            (duration_after_heat.ln() / self.duration_decrease_per_oc.ln()).ceil() as i64;
        let extra_heat = heat_overclocks.saturating_sub(needed_heat).max(0);
        let extra_regular = regular_overclocks.saturating_sub(needed_regular).max(0);
        let heat_multiplier = 4f64.powi(extra_heat as i32);
        let regular_multiplier = self.duration_decrease_per_oc.powi(extra_regular as i32);

        let correction = if heat_overclocks >= needed_heat {
            4f64.powi(needed_heat as i32) / duration
        } else if regular_overclocks >= needed_regular {
            self.duration_decrease_per_oc.powi(needed_regular as i32) / duration_after_heat
        } else {
            return 1.0;
        };
        (heat_multiplier * regular_multiplier * correction).ceil()
    }

    /// `calculateOverclock`: the duration in ticks of one run with `parallel` parallels.
    fn overclocked_duration(&self, recipe_eut: u64, duration: f64, parallel: u64) -> u64 {
        if self.no_overclock {
            return duration.ceil().max(1.0) as u64;
        }
        let recipe_power = self.recipe_power(recipe_eut, parallel);
        let machine_power = self.machine_power(parallel);
        let mut overclocks = self
            .max_overclocks_i64()
            .min(tiers_above(machine_power, recipe_power));
        if !self.amperage_oc {
            let voltage_tier_machine = log4_ceil(self.voltage / 8).max(1);
            let voltage_tier_recipe = log4_ceil(recipe_eut / 8).max(1);
            overclocks = overclocks.min(voltage_tier_machine - voltage_tier_recipe);
        }
        let overclocks = overclocks.max(0);
        let heat_overclocks = self.heat_overclocks().min(overclocks);
        let regular_overclocks = overclocks - heat_overclocks;
        let duration = duration
            / 4f64.powi(heat_overclocks as i32)
            / self
                .duration_decrease_per_oc
                .powi(regular_overclocks as i32);
        duration.max(1.0) as u64
    }

    /// One run of the machine on `recipe`, with at most `available_inputs` parallels worth of inputs in the machine.
    ///
    /// Mirrors `ParallelHelper.determineParallel` followed by the overclock calculation.
    pub fn run(
        &self,
        recipe_eut: u64,
        recipe_duration: u64,
        available_inputs: u64,
    ) -> Result<Run, Error> {
        if let Some(heat) = &self.heat
            && heat.required
            && heat.recipe > heat.machine
        {
            return Err(Error::NotEnoughHeat {
                provided: heat.machine,
                required: heat.recipe,
            });
        }

        let available_eut = self.voltage.saturating_mul(self.amperage);
        let discounted_eut =
            (recipe_eut as f64 * self.eu_modifier * self.heat_discount_multiplier()).ceil() as u64;
        if available_eut < discounted_eut {
            return Err(Error::NotEnoughEnergy {
                provided: available_eut,
                required: discounted_eut,
            });
        }
        if let Some(skips) = self.max_tier_skips {
            let max_recipe_eut = self.voltage.saturating_mul(4u64.saturating_pow(skips));
            if recipe_eut > max_recipe_eut {
                return Err(Error::VoltageTooLow {
                    voltage: self.voltage,
                    required: recipe_eut,
                });
            }
        }

        let duration = recipe_duration as f64 * self.duration_modifier;
        let original_max_parallel = self.max_parallel.clamp(1, i32::MAX as u64);
        let max_parallel = match self.duration_under_one_tick {
            Some(under_one_tick) if under_one_tick < 1.0 => {
                (original_max_parallel as f64 / under_one_tick) as u64
            }
            Some(_) => original_max_parallel,
            None => {
                (original_max_parallel as f64
                    * self.multiplier_under_one_tick(recipe_eut, duration, original_max_parallel))
                    as u64
            }
        }
        .min(i32::MAX as u64);

        let mut parallel = max_parallel.min(available_inputs.max(1));
        if let Some(by_power) = available_eut.checked_div(discounted_eut) {
            parallel = parallel.min(by_power);
        }
        let parallel = parallel.max(1);

        let duration = match self.duration_under_one_tick {
            Some(under_one_tick) => under_one_tick,
            None => duration,
        };
        let ticks =
            self.overclocked_duration(recipe_eut, duration, original_max_parallel.min(parallel));
        Ok(Run { parallel, ticks })
    }
}

/// The outcome of one machine run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// Recipes processed in this run.
    pub parallel: u64,
    /// Duration of the run in ticks.
    pub ticks: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_match_gregtech() {
        assert_eq!(tier(8), 0);
        assert_eq!(tier(32), 1);
        assert_eq!(tier(33), 2);
        assert_eq!(tier(64), 2);
        assert_eq!(tier(2048), 4);
        assert_eq!(tier(4096), 5);
        assert_eq!(coil_heat(1), 1801);
        assert_eq!(coil_heat(2), 2701);
    }

    #[test]
    fn single_parallel_overclocks() {
        // 30 EU/t, 100 ticks on one HV hatch: 2 tiers above LV, so 2 overclocks to 25 ticks.
        let setup = Setup::new(1, 1.0, 1.0, 512, 1);
        assert_eq!(
            setup.run(30, 100, u64::MAX).unwrap(),
            Run {
                parallel: 1,
                ticks: 25
            }
        );
    }

    #[test]
    fn parallels_share_the_power() {
        // 16 parallels of a 30 EU/t recipe on 2A EV: 480 EU/t of 4096, one overclock left.
        let setup = Setup::new(16, 1.0, 1.0, 2048, 2);
        assert_eq!(
            setup.run(30, 100, u64::MAX).unwrap(),
            Run {
                parallel: 16,
                ticks: 50
            }
        );
    }

    #[test]
    fn sub_tick_overclocks_add_parallels() {
        // 1 tick recipe, 1 parallel, 4 overclocks at IV: the 4 spare overclocks become 2^4 = 16 parallels.
        let setup = Setup::new(1, 1.0, 1.0, 8192, 1);
        assert_eq!(
            setup.run(30, 1, u64::MAX).unwrap(),
            Run {
                parallel: 16,
                ticks: 1
            }
        );
    }

    #[test]
    fn heat_gives_perfect_overclocks_and_discounts() {
        // HV on an MV recipe with 1800K to spare: the one overclock is a perfect one.
        let setup = Setup::new(1, 1.0, 1.0, 512, 1).heat(Heat {
            machine: 3601,
            recipe: 1801,
            overclock: true,
            discount: true,
            required: true,
        });
        assert_eq!(
            setup.run(120, 400, u64::MAX).unwrap(),
            Run {
                parallel: 1,
                ticks: 100
            }
        );
        let cold = Setup::new(1, 1.0, 1.0, 128, 1).heat(Heat {
            machine: 1801,
            recipe: 2700,
            overclock: true,
            discount: true,
            required: true,
        });
        assert!(matches!(
            cold.run(120, 400, u64::MAX),
            Err(Error::NotEnoughHeat { .. })
        ));
    }

    #[test]
    fn energy_and_voltage_limits() {
        let setup = Setup::new(1, 1.0, 1.0, 32, 1);
        assert!(matches!(
            setup.run(120, 100, u64::MAX),
            Err(Error::NotEnoughEnergy { .. })
        ));
        let setup = Setup::new(1, 1.0, 1.0, 32, 16);
        assert!(matches!(
            setup.run(480, 100, u64::MAX),
            Err(Error::VoltageTooLow { .. })
        ));
    }

    #[test]
    fn perfect_overclocks_divide_the_duration_by_four() {
        // 30 EU/t at 512 V: two overclocks, 200 / 4 / 4 = 12 ticks (normal: 200 / 2 / 2 = 50).
        let perfect = Setup::new(1, 1.0, 1.0, 512, 1).perfect();
        assert_eq!(perfect.run(30, 200, u64::MAX).unwrap().ticks, 12);
        let normal = Setup::new(1, 1.0, 1.0, 512, 1);
        assert_eq!(normal.run(30, 200, u64::MAX).unwrap().ticks, 50);
    }

    #[test]
    fn overclock_limits() {
        let limited = Setup::new(1, 1.0, 1.0, 512, 1).max_overclocks(1);
        assert_eq!(limited.run(30, 200, u64::MAX).unwrap().ticks, 100);

        let mut none = Setup::new(1, 1.0, 1.0, 512, 1);
        none.no_overclock = true;
        assert_eq!(none.run(30, 200, u64::MAX).unwrap().ticks, 200);
    }

    #[test]
    fn available_inputs_limit_parallels() {
        let setup = Setup::new(64, 1.0, 1.0, 2048, 4);
        assert_eq!(setup.run(30, 200, 3).unwrap().parallel, 3);
    }

    #[test]
    fn modifiers_apply() {
        // 200 ticks at 200% speed, 50% EU: 30 EU/t becomes 15, one parallel at 32 V, no overclock.
        let setup = Setup::new(1, 2.0, 0.5, 32, 1);
        assert_eq!(
            setup.run(30, 200, u64::MAX).unwrap(),
            Run {
                parallel: 1,
                ticks: 100
            }
        );
    }

    #[test]
    fn zero_duration_recipes_do_not_break() {
        let setup = Setup::new(16, 1.0, 1.0, 2048, 1);
        let run = setup.run(30, 0, u64::MAX).unwrap();
        assert!(run.parallel >= 1);
    }

    #[test]
    fn extreme_power_does_not_overflow() {
        let setup = Setup::new(u64::MAX / 2, 1.0, 1.0, 1 << 40, 1 << 31).unlimited_tier_skips();
        let run = setup
            .run(u64::MAX / 4, u64::MAX / 4, u64::MAX)
            .unwrap_or(Run {
                parallel: 1,
                ticks: 1,
            });
        assert!(run.ticks >= 1 && run.parallel >= 1);
    }
}
