use super::base::{BaseHardware, PlatformSpecificHardware};
use super::serial::clean_serial;
use super::traits::{constants::UNKNOWN_VALUE, HardwareProvider};
use battery::units::{Energy, Ratio};
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::process::{Command, Stdio};

pub struct LinuxHardware;

impl HardwareProvider for LinuxHardware {
    fn cpu_model() -> String {
        BaseHardware::cpu_model()
    }

    fn cpu_cores() -> u32 {
        BaseHardware::cpu_cores()
    }

    fn hostname() -> String {
        BaseHardware::hostname()
    }

    fn mac_address() -> String {
        BaseHardware::mac_address()
    }

    fn cpu_cache() -> (u64, u64, u64) {
        BaseHardware::cpu_cache()
    }

    fn local_ip() -> String {
        BaseHardware::local_ip()
    }

    fn device_serial() -> String {
        <Self as PlatformSpecificHardware>::device_serial()
    }

    fn has_battery() -> bool {
        BaseHardware::has_battery()
    }

    fn memory_info() -> (u64, u64) {
        BaseHardware::memory_info()
    }

    fn disk_info() -> (u64, u64) {
        BaseHardware::disk_info()
    }

    fn battery_info() -> (Ratio, Energy) {
        BaseHardware::battery_info()
    }

    fn external_ip() -> String {
        BaseHardware::external_ip()
    }

    fn manufactured_date() -> String {
        <Self as PlatformSpecificHardware>::manufactured_date()
    }

    fn system_manufacturer() -> String {
        <Self as PlatformSpecificHardware>::system_manufacturer()
    }

    fn system_product_name() -> String {
        <Self as PlatformSpecificHardware>::system_product_name()
    }
}

impl PlatformSpecificHardware for LinuxHardware {
    fn device_serial() -> String {
        Self::resolve_board_serial(
            fs::read_to_string("/sys/class/dmi/id/board_serial"),
            Self::request_privileged_board_serial,
        )
    }

    fn manufactured_date() -> String {
        Self::get_manufactured_date().unwrap_or_else(|| UNKNOWN_VALUE.to_string())
    }

    fn system_manufacturer() -> String {
        Self::get_system_manufacturer().unwrap_or_else(|| UNKNOWN_VALUE.to_string())
    }

    fn system_product_name() -> String {
        Self::get_system_product_name().unwrap_or_else(|| UNKNOWN_VALUE.to_string())
    }
}

impl LinuxHardware {
    fn resolve_board_serial(
        result: io::Result<String>,
        privileged_lookup: impl FnOnce() -> String,
    ) -> String {
        match result {
            Ok(value) => clean_serial(&value)
                .unwrap_or_else(|| "Unavailable (board serial not provided)".into()),
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => privileged_lookup(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                "Unavailable (board serial not exposed)".into()
            }
            Err(_) => "Unavailable (cannot read board serial)".into(),
        }
    }

    /// Ask for consent before elevating only the board-serial command.
    fn request_privileged_board_serial() -> String {
        let denied = "Unavailable (permission denied)";
        if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
            return denied.into();
        }
        eprint!("Read motherboard serial using sudo dmidecode -s baseboard-serial-number? [y/N] ");
        if io::stderr().flush().is_err() {
            return denied.into();
        }
        let mut answer = String::new();
        if io::stdin().read_line(&mut answer).is_err()
            || !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
        {
            return denied.into();
        }
        // sudo owns authentication. Never capture or handle the password.
        match Command::new("sudo")
            .args(["--", "dmidecode", "-s", "baseboard-serial-number"])
            .stdin(Stdio::inherit())
            .stderr(Stdio::inherit())
            .output()
        {
            Ok(output) if output.status.success() => {
                clean_serial(&String::from_utf8_lossy(&output.stdout))
                    .unwrap_or_else(|| "Unavailable (board serial not provided)".into())
            }
            Ok(_) => {
                "Unavailable (sudo lookup failed; check permissions and dmidecode installation)"
                    .into()
            }
            Err(_) => "Unavailable (cannot run sudo; install sudo and dmidecode)".into(),
        }
    }

    /// Get manufacturing date from various Linux sources
    fn get_manufactured_date() -> Option<String> {
        // Try BIOS date first
        if let Some(date) = Self::read_dmi_file("/sys/class/dmi/id/bios_date") {
            if !date.is_empty() && date != "Not Specified" {
                return Some(Self::format_bios_date(&date));
            }
        }

        // Try chassis/board serial which sometimes contains date info
        let serial_paths = [
            "/sys/class/dmi/id/chassis_serial",
            "/sys/class/dmi/id/board_serial",
        ];

        for path in &serial_paths {
            if let Some(serial) = Self::read_dmi_file(path) {
                if let Some(date) = Self::extract_date_from_serial(&serial) {
                    return Some(date);
                }
            }
        }

        // Try dmidecode as last resort (requires root)
        Self::get_date_from_dmidecode()
    }

    /// Format BIOS date to more readable format
    fn format_bios_date(bios_date: &str) -> String {
        // BIOS dates are usually in MM/DD/YYYY or DD/MM/YYYY format
        if let Some(formatted) = Self::parse_date_format(bios_date) {
            return formatted;
        }
        bios_date.to_string()
    }

    /// Try to parse and format date strings
    fn parse_date_format(date_str: &str) -> Option<String> {
        // Handle MM/DD/YYYY format
        let parts: Vec<&str> = date_str.split('/').collect();
        if parts.len() == 3 {
            if let (Ok(month), Ok(_day), Ok(year)) = (
                parts[0].parse::<u32>(),
                parts[1].parse::<u32>(),
                parts[2].parse::<u32>(),
            ) {
                if year >= 1000 && month >= 1 && month <= 12 {
                    let month_name = match month {
                        1 => "Jan",
                        2 => "Feb",
                        3 => "Mar",
                        4 => "Apr",
                        5 => "May",
                        6 => "Jun",
                        7 => "Jul",
                        8 => "Aug",
                        9 => "Sep",
                        10 => "Oct",
                        11 => "Nov",
                        12 => "Dec",
                        _ => return None,
                    };

                    return Some(format!("{} {}", month_name, year));
                }
            }
        }

        None
    }

    /// Try to extract manufacturing date from serial numbers
    fn extract_date_from_serial(serial: &str) -> Option<String> {
        // Some manufacturers encode date in serial numbers
        // This is a simplified implementation - real-world would need
        // manufacturer-specific decoding

        // Look for 4-digit year patterns (20XX)
        for i in 0..serial.len().saturating_sub(3) {
            let substring = &serial[i..i + 4];
            if let Ok(year) = substring.parse::<u32>() {
                if year >= 2000 && year <= 2030 {
                    return Some(year.to_string());
                }
            }
        }

        // Look for 2-digit year patterns (1X for 201X)
        for i in 0..serial.len().saturating_sub(1) {
            let substring = &serial[i..i + 2];
            if let Ok(year_suffix) = substring.parse::<u32>() {
                if year_suffix >= 10 && year_suffix <= 30 {
                    return Some(format!("{}", 2000 + year_suffix));
                }
            }
        }

        None
    }

    /// Try to get manufacturing date using dmidecode (requires root)
    fn get_date_from_dmidecode() -> Option<String> {
        Command::new("dmidecode")
            .args(&["-t", "system"])
            .output()
            .ok()
            .and_then(|output| {
                let output_str = String::from_utf8_lossy(&output.stdout);
                for line in output_str.lines() {
                    let line = line.trim();
                    if line.starts_with("Serial Number:") || line.starts_with("Version:") {
                        if let Some(value) = line.split(':').nth(1) {
                            let value = value.trim();
                            if let Some(date) = Self::extract_date_from_serial(value) {
                                return Some(date);
                            }
                        }
                    }
                }
                None
            })
    }

    /// Get system manufacturer from DMI
    fn get_system_manufacturer() -> Option<String> {
        Self::read_dmi_file("/sys/class/dmi/id/sys_vendor")
            .filter(|s| !s.is_empty() && s != "To be filled by O.E.M.")
    }

    /// Get system product name from DMI
    fn get_system_product_name() -> Option<String> {
        Self::read_dmi_file("/sys/class/dmi/id/product_name")
            .filter(|s| !s.is_empty() && s != "To be filled by O.E.M.")
    }

    /// Read and clean DMI file content
    fn read_dmi_file(path: &str) -> Option<String> {
        fs::read_to_string(path)
            .ok()
            .map(|content| content.trim().to_string())
            .filter(|content| !content.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_board_serial_without_elevation() {
        assert_eq!(
            LinuxHardware::resolve_board_serial(Ok(" BOARD-TEST\n".into()), || {
                panic!("readable board serial must not request sudo")
            }),
            "BOARD-TEST"
        );
    }

    #[test]
    fn requests_privileged_lookup_only_for_permission_denied() {
        let error = io::Error::from(io::ErrorKind::PermissionDenied);
        assert_eq!(
            LinuxHardware::resolve_board_serial(Err(error), || "BOARD-TEST".into()),
            "BOARD-TEST"
        );
    }

    #[test]
    fn preserves_permission_denied_when_consent_is_declined() {
        let error = io::Error::from(io::ErrorKind::PermissionDenied);
        assert_eq!(
            LinuxHardware::resolve_board_serial(Err(error), || {
                "Unavailable (permission denied)".into()
            }),
            "Unavailable (permission denied)"
        );
    }

    #[test]
    fn unavailable_board_serial_does_not_request_elevation() {
        for result in [
            Ok("To be filled by O.E.M.".into()),
            Err(io::Error::from(io::ErrorKind::NotFound)),
            Err(io::Error::from(io::ErrorKind::InvalidData)),
        ] {
            let value = LinuxHardware::resolve_board_serial(result, || {
                panic!("only permission denied may request sudo")
            });
            assert!(value.starts_with("Unavailable ("));
        }
    }
}
