#[path = "../../drivers/hardware/mod.rs"]
mod hardware;
use colored::*;

#[path = "../shared/formats.rs"]
mod formats;

pub fn show_hdw_info() {
    let (l1, l2, l3) = hardware::get_cpu_cache();
    let memory_gb = formats::kb_to_gb(hardware::get_mem_total());
    let disk_total_gb = formats::bytes_to_gb(hardware::get_disk_size());
    let disk_free_gb = formats::bytes_to_gb(hardware::get_disk_free());

    println!("CPU Model: {}", hardware::get_cpu_model());
    println!("CPU Cores: {}", hardware::get_cpu_num());
    println!(
        "CPU Cache: L1:{}, L2:{}, L3:{}",
        formats::bytes_to_mb(l1),
        formats::bytes_to_mb(l2),
        formats::bytes_to_mb(l3)
    );
    println!("Total RAM: {memory_gb}");
    println!("Total disc size: {disk_total_gb}");
    println!("Total disc available: {disk_free_gb}");
    println!("Hostname: {}", hardware::get_host_name());
    println!(
        "Manufacturer: {}",
        hardware::get_system_manufacturer().yellow()
    );
    println!("Product Name: {}", hardware::get_system_product_name());
    if let Some(date) = hardware::get_bios_date() {
        println!("BIOS release date: {date} (not device manufacture date)");
    }

    print_battery_info();
}

pub fn show_network_info() {
    println!("MAC address: {}", hardware::get_mac_address());
    println!("Local IP address: {}", hardware::get_local_ip_address());
    println!(
        "External IP address: {}",
        hardware::get_external_ip_address().yellow()
    );
    println!("Device serial number: {}", hardware::get_device_serial());
}

fn print_battery_info() {
    for line in battery_lines(hardware::battery_info::read_batteries()) {
        println!("{line}");
    }
}

fn battery_lines(
    result: Result<Vec<Result<hardware::battery_info::BatteryReport, &'static str>>, &'static str>,
) -> Vec<String> {
    let batteries = match result {
        Ok(batteries) if batteries.is_empty() => {
            return vec!["Battery: Not detected".into()];
        }
        Ok(batteries) => batteries,
        Err(reason) => return vec![format!("Battery: Unavailable ({reason})")],
    };
    let multiple = batteries.len() > 1;
    let mut lines = Vec::new();
    for (index, battery) in batteries.into_iter().enumerate() {
        let label = if multiple {
            format!("Battery {}", index + 1)
        } else {
            "Battery".into()
        };
        match battery {
            Ok(report) => {
                let percent = |value: Option<f32>| {
                    value
                        .map(|v| format!("{v:.2}%"))
                        .unwrap_or_else(|| "Unavailable".into())
                };
                lines.push(format!(
                    "{label} health: {} (capacity retained, not remaining lifespan)",
                    percent(report.health_percent)
                ));
                lines.push(format!(
                    "{label} cycle count: {}",
                    report
                        .cycles
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "Unavailable".into())
                ));
            }
            Err(reason) => lines.push(format!("{label}: Unavailable ({reason})")),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use hardware::battery_info::BatteryReport;

    #[test]
    fn missing_battery_and_read_errors_are_distinct() {
        assert_eq!(battery_lines(Ok(vec![])), vec!["Battery: Not detected"]);
        assert_eq!(
            battery_lines(Err("cannot enumerate batteries")),
            vec!["Battery: Unavailable (cannot enumerate batteries)"]
        );
    }

    #[test]
    fn reports_all_batteries_and_preserves_partial_errors() {
        let lines = battery_lines(Ok(vec![
            Ok(BatteryReport {
                health_percent: Some(80.0),
                charge_percent: Some(0.0),
                cycles: None,
            }),
            Err("cannot read battery data"),
        ]));
        assert!(lines[0].starts_with("Battery 1 health: 80.00%"));
        assert_eq!(lines[1], "Battery 1 cycle count: Unavailable");
        assert_eq!(
            lines[2],
            "Battery 2: Unavailable (cannot read battery data)"
        );
        assert!(lines.iter().all(|line| !line.contains("current charge")));
    }
}
