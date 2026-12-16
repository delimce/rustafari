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
        // DMI BIOS dates and arbitrary serial digits cannot date device assembly.
        "Unavailable (no verified device manufacture date source)".into()
    }

    fn bios_date() -> Option<String> {
        Self::read_dmi_file("/sys/class/dmi/id/bios_date")
            .filter(|value| super::serial::clean_serial(value).is_some())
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
    fn manufacture_date_does_not_guess_from_bios_or_serial() {
        assert_eq!(
            <LinuxHardware as PlatformSpecificHardware>::manufactured_date(),
            "Unavailable (no verified device manufacture date source)"
        );
    }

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
