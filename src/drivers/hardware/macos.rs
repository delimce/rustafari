use super::base::{BaseHardware, PlatformSpecificHardware};
use super::serial::ioreg_serial;
use super::traits::{constants::UNKNOWN_VALUE, HardwareProvider};
use battery::units::{Energy, Ratio};
use std::process::Command;

pub struct MacOSHardware;

impl HardwareProvider for MacOSHardware {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manufacture_date_does_not_guess_from_serial() {
        assert_eq!(
            <MacOSHardware as PlatformSpecificHardware>::manufactured_date(),
            "Unavailable (no verified device manufacture date source)"
        );
        assert_eq!(
            <MacOSHardware as PlatformSpecificHardware>::bios_date(),
            None
        );
    }
}

impl PlatformSpecificHardware for MacOSHardware {
    fn device_serial() -> String {
        // MLB is the main logic board serial, not IOPlatformSerialNumber.
        // Some Macs do not publish a board serial through IORegistry.
        match Command::new("ioreg")
            .args(["-l", "-p", "IODeviceTree"])
            .output()
        {
            Ok(output) if output.status.success() => ioreg_serial(
                &String::from_utf8_lossy(&output.stdout),
                &["MLB", "board-serial-number"],
            )
            .unwrap_or_else(|| "Unavailable (board serial not exposed)".into()),
            _ => "Unavailable (cannot read board serial)".into(),
        }
    }

    fn manufactured_date() -> String {
        // Serial formats are not a verified device manufacturing-date source.
        "Unavailable (no verified device manufacture date source)".into()
    }

    fn system_manufacturer() -> String {
        "Apple Inc.".to_string()
    }

    fn system_product_name() -> String {
        Self::get_system_product_name().unwrap_or_else(|| UNKNOWN_VALUE.to_string())
    }
}

impl MacOSHardware {
    /// Get serial number from system_profiler command
    fn get_serial_from_system_profiler() -> Option<String> {
        Command::new("system_profiler")
            .args(&["SPHardwareDataType"])
            .output()
            .ok()
            .and_then(|output| {
                let output_str = String::from_utf8_lossy(&output.stdout);
                for line in output_str.lines() {
                    if line.trim().starts_with("Serial Number (system):") {
                        if let Some(serial) = line.split(':').nth(1) {
                            let serial = serial.trim();
                            if !serial.is_empty() && serial != "Not Available" {
                                return Some(serial.to_string());
                            }
                        }
                    }
                }
                None
            })
    }

    /// Get serial number from ioreg command
    fn get_serial_from_ioreg() -> Option<String> {
        Command::new("ioreg")
            .args(&["-c", "IOPlatformExpertDevice", "-d", "2"])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| {
                ioreg_serial(
                    &String::from_utf8_lossy(&output.stdout),
                    &["IOPlatformSerialNumber"],
                )
            })
    }

    /// Get system product name using system_profiler or sysctl
    fn get_system_product_name() -> Option<String> {
        // Try to get model from system_profiler
        if let Ok(output) = Command::new("system_profiler")
            .args(&["SPHardwareDataType"])
            .output()
        {
            let output_str = String::from_utf8_lossy(&output.stdout);
            for line in output_str.lines() {
                if line.trim().starts_with("Model Name:") {
                    if let Some(model) = line.split(':').nth(1) {
                        return Some(model.trim().to_string());
                    }
                }
                if line.trim().starts_with("Model Identifier:") {
                    if let Some(model) = line.split(':').nth(1) {
                        return Some(model.trim().to_string());
                    }
                }
            }
        }

        // Fallback to sysctl
        Command::new("sysctl")
            .args(&["-n", "hw.model"])
            .output()
            .ok()
            .and_then(|output| {
                let result = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !result.is_empty() {
                    Some(result)
                } else {
                    None
                }
            })
    }
}
