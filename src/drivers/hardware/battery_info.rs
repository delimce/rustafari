use battery::{
    units::{energy::watt_hour, ratio::percent},
    Manager,
};

/// Capacity health is not remaining charge or remaining service lifetime.
pub struct BatteryReport {
    pub health_percent: Option<f32>,
    pub charge_percent: Option<f32>,
    pub cycles: Option<u32>,
}

fn health_percent(full: f32, design: f32) -> Option<f32> {
    if !full.is_finite() || !design.is_finite() || full <= 0.0 || design <= 0.0 {
        return None;
    }
    let value = full / design * 100.0;
    value.is_finite().then_some(value.min(100.0))
}

fn charge_percent(value: f32) -> Option<f32> {
    (value.is_finite() && (0.0..=100.0).contains(&value)).then_some(value)
}

/// An empty list means no battery was detected. Errors never become 0% or N/A.
pub fn read_batteries() -> Result<Vec<Result<BatteryReport, &'static str>>, &'static str> {
    let manager = Manager::new().map_err(|_| "cannot initialize battery reader")?;
    let batteries = manager
        .batteries()
        .map_err(|_| "cannot enumerate batteries")?;
    Ok(batteries
        .map(|battery| {
            battery
                .map(|battery| BatteryReport {
                    health_percent: health_percent(
                        battery.energy_full().get::<watt_hour>(),
                        battery.energy_full_design().get::<watt_hour>(),
                    ),
                    charge_percent: charge_percent(battery.state_of_charge().get::<percent>()),
                    cycles: battery.cycle_count(),
                })
                .map_err(|_| "cannot read battery data")
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_measures_retained_capacity() {
        assert_eq!(health_percent(40.0, 50.0), Some(80.0));
        assert_eq!(health_percent(55.0, 50.0), Some(100.0));
    }

    #[test]
    fn invalid_capacity_is_unavailable_not_zero_health() {
        for (full, design) in [
            (0.0, 50.0),
            (50.0, 0.0),
            (-1.0, 50.0),
            (50.0, -1.0),
            (f32::NAN, 50.0),
            (50.0, f32::INFINITY),
            (f32::MAX, f32::MIN_POSITIVE),
        ] {
            assert_eq!(health_percent(full, design), None);
        }
    }

    #[test]
    fn charge_accepts_empty_battery_but_rejects_invalid_readings() {
        assert_eq!(charge_percent(0.0), Some(0.0));
        assert_eq!(charge_percent(100.0), Some(100.0));
        for value in [-1.0, 101.0, f32::NAN, f32::INFINITY] {
            assert_eq!(charge_percent(value), None);
        }
    }
}
