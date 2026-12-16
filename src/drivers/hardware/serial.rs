//! Board serial validation and IORegistry parsing, shared for portable tests.

pub(super) fn clean_serial(value: &str) -> Option<String> {
    let value = value.trim_matches('\0').trim();
    let placeholder = value.to_ascii_lowercase();
    if value.is_empty()
        || matches!(
            placeholder.as_str(),
            "unknown"
                | "none"
                | "default string"
                | "not specified"
                | "not available"
                | "to be filled by o.e.m."
                | "to be filled by o.e.m"
        )
        || value.chars().all(|c| c == '0' || c == '-')
    {
        None
    } else {
        Some(value.to_string())
    }
}

pub(super) fn ioreg_serial(output: &str, keys: &[&str]) -> Option<String> {
    for key in keys {
        for line in output.lines() {
            let Some((name, value)) = line.trim().split_once(" = ") else {
                continue;
            };
            if name.trim_matches('"') != *key {
                continue;
            }
            let value = value.trim();
            // IORegistry uses strings, quoted data, or hexadecimal data.
            let data = value
                .strip_prefix('<')
                .and_then(|v| v.strip_suffix('>'))
                .unwrap_or(value);
            let decoded =
                if let Some(text) = data.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
                    Some(text.to_string())
                } else if value.starts_with('<') && data.len() % 2 == 0 && data.is_ascii() {
                    let bytes: Option<Vec<u8>> = (0..data.len())
                        .step_by(2)
                        .map(|i| u8::from_str_radix(&data[i..i + 2], 16).ok())
                        .collect();
                    bytes.and_then(|bytes| String::from_utf8(bytes).ok())
                } else {
                    None
                };
            if let Some(serial) = decoded.and_then(|s| clean_serial(&s)) {
                return Some(serial);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_and_placeholder_serials() {
        for value in [
            "",
            "  ",
            "Unknown",
            "Not Specified",
            "To Be Filled By O.E.M.",
            "0000",
        ] {
            assert_eq!(clean_serial(value), None);
        }
        assert_eq!(clean_serial(" BOARD-TEST \0"), Some("BOARD-TEST".into()));
    }

    #[test]
    fn parses_ioreg_value_not_property_name() {
        assert_eq!(
            ioreg_serial(
                r#" "IOPlatformSerialNumber" = "SYSTEM-TEST" "#,
                &["IOPlatformSerialNumber"]
            ),
            Some("SYSTEM-TEST".into())
        );
    }

    #[test]
    fn parses_board_strings_and_data() {
        for value in [
            r#""BOARD-TEST""#,
            r#"<"BOARD-TEST">"#,
            "<424f4152442d5445535400>",
        ] {
            let output = format!("\"MLB\" = {value}");
            assert_eq!(ioreg_serial(&output, &["MLB"]), Some("BOARD-TEST".into()));
        }
    }

    #[test]
    fn does_not_substitute_system_serial_for_board() {
        assert_eq!(
            ioreg_serial(
                r#""IOPlatformSerialNumber" = "SYSTEM-TEST""#,
                &["MLB", "board-serial-number"]
            ),
            None
        );
    }

    #[test]
    fn rejects_malformed_data_and_uses_next_board_property() {
        for value in ["<ff>", "<123>", "<zz>", "<é>", r#""Unknown""#] {
            let output = format!("\"MLB\" = {value}\n\"board-serial-number\" = \"BOARD-TEST\"");
            assert_eq!(
                ioreg_serial(&output, &["MLB", "board-serial-number"]),
                Some("BOARD-TEST".into())
            );
        }
    }
}
