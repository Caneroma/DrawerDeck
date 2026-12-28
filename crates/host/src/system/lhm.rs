//! LibreHardwareMonitor `data.json` tree parsing.

use std::collections::HashSet;

use deck_protocol::{HardwareSensor, SensorKind};
use serde_json::Value;

/// Parse a LibreHardwareMonitor JSON tree into normalized hardware sensors.
///
/// The tree is recursively shaped `{Text, Value, Children}`. Leaf nodes that
/// carry a recognized numeric reading with a supported unit become sensors.
/// Empty, `N/A`, and disabled nodes/subtrees are skipped.
pub fn parse_lhm_data(json: &Value) -> Vec<HardwareSensor> {
    let mut sensors = Vec::new();
    let mut used_ids = HashSet::new();
    let ancestors = Vec::new();
    visit(json, &ancestors, &mut used_ids, &mut sensors);
    sensors
}

fn visit(
    node: &Value,
    ancestors: &[String],
    used_ids: &mut HashSet<String>,
    out: &mut Vec<HardwareSensor>,
) {
    if !node.is_object() || node_is_disabled(node) {
        return;
    }

    let text = node
        .get("Text")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let value = match node.get("Value") {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    };

    if !text.is_empty()
        && !is_generic_node(text)
        && let Some((kind, reading)) = classify_reading(&value)
    {
        let mut segments: Vec<&str> = ancestors.iter().map(String::as_str).collect();
        segments.push(text);
        let id = unique_id(&segments, used_ids);
        let group = if ancestors.is_empty() {
            "Sensors".to_string()
        } else {
            ancestors.join(" / ")
        };
        out.push(HardwareSensor {
            id,
            label: text.to_string(),
            group,
            kind: kind as i32,
            value: reading,
        });
    }

    if let Some(children) = node.get("Children").and_then(Value::as_array) {
        let mut child_ancestors = ancestors.to_vec();
        if !text.is_empty() && !is_generic_node(text) {
            child_ancestors.push(text.to_string());
        }
        for child in children {
            visit(child, &child_ancestors, used_ids, out);
        }
    }
}

fn is_generic_node(text: &str) -> bool {
    text.eq_ignore_ascii_case("sensor") || text.eq_ignore_ascii_case("computer")
}

fn node_is_disabled(node: &Value) -> bool {
    for key in ["Disabled", "disabled"] {
        match node.get(key) {
            Some(Value::Bool(true)) => return true,
            Some(Value::String(value)) if value.trim().eq_ignore_ascii_case("true") => {
                return true;
            }
            Some(Value::Number(number)) if number.as_i64() == Some(1) => return true,
            _ => {}
        }
    }
    if let Some(text) = node.get("Text").and_then(Value::as_str) {
        let normalized = text.trim().to_ascii_lowercase();
        if normalized == "disabled" || normalized.contains("disabled") {
            return true;
        }
    }
    if let Some(value) = node.get("Value").and_then(Value::as_str)
        && value.trim().eq_ignore_ascii_case("disabled")
    {
        return true;
    }
    false
}

fn unique_id(segments: &[&str], used_ids: &mut HashSet<String>) -> String {
    let base = segments.join("/");
    if used_ids.insert(base.clone()) {
        return base;
    }
    for suffix in 2u32.. {
        let candidate = format!("{base}#{suffix}");
        if used_ids.insert(candidate.clone()) {
            return candidate;
        }
    }
    unreachable!("u32 suffix space exhausted")
}

/// Classify a LibreHardwareMonitor reading string into a sensor kind and value.
///
/// Supported units are `°C`, `RPM`, `W`, `%`, `V`, and `MHz`. Anything without
/// a numeric value or with an unrecognized/empty unit is ignored.
pub fn classify_reading(value: &str) -> Option<(SensorKind, f64)> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut end = 0usize;
    let mut seen_digit = false;
    let mut seen_dot = false;
    for (index, ch) in trimmed.char_indices() {
        if ch.is_ascii_digit() {
            seen_digit = true;
            end = index + ch.len_utf8();
        } else if (ch == '+' || ch == '-') && index == 0 {
            end = index + ch.len_utf8();
        } else if ch == '.' && !seen_dot {
            seen_dot = true;
            end = index + ch.len_utf8();
        } else {
            break;
        }
    }
    if !seen_digit {
        return None;
    }

    let number = trimmed[..end].parse::<f64>().ok()?;
    if !number.is_finite() {
        return None;
    }
    let unit = trimmed[end..].trim();
    let kind = match unit {
        "°C" | "C" => SensorKind::TemperatureC,
        "W" | "w" => SensorKind::PowerW,
        "%" => SensorKind::Percent,
        "V" | "v" => SensorKind::VoltageV,
        unit if unit.eq_ignore_ascii_case("RPM") => SensorKind::FanRpm,
        unit if unit.eq_ignore_ascii_case("MHz") => SensorKind::ClockMhz,
        _ => return None,
    };
    Some((kind, number))
}

/// The watts of the processor and of a graphics card of its own, from LibreHardwareMonitor's
/// "Powers" group: "CPU Package" (Intel) or "Package" (AMD), and "GPU Package" or "GPU Power".
/// A value of 0 or none is no reading.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn power_of(sensors: &[HardwareSensor]) -> (Option<f64>, Option<f64>) {
    let watts = |labels: &[&str]| {
        sensors
            .iter()
            .find(|sensor| {
                sensor.kind == SensorKind::PowerW as i32
                    && sensor.group.rsplit(" / ").next() == Some("Powers")
                    && labels.contains(&sensor.label.as_str())
                    && sensor.value > 0.0
            })
            .map(|sensor| sensor.value)
    };
    (
        watts(&["CPU Package", "Package"]),
        watts(&["GPU Package", "GPU Power"]),
    )
}

#[cfg(test)]
mod power_tests {
    use super::*;

    const PAGE: &str = r#"{"Text":"Sensor","Children":[
        {"Text":"Machine","Children":[
            {"Text":"Intel Core","Children":[
                {"Text":"Powers","Children":[
                    {"Text":"CPU Package","Value":"23.5 W"},
                    {"Text":"CPU Cores","Value":"18.0 W"}
                ]}
            ]},
            {"Text":"NVIDIA Card","Children":[
                {"Text":"Powers","Children":[
                    {"Text":"GPU Package","Value":"41.0 W"}
                ]}
            ]}
        ]},
        {"Text":"Other","Children":[
            {"Text":"Package","Value":"0 W"}
        ]}
    ]}"#;

    #[test]
    fn power_of_reads_the_package_of_each_chip_from_the_powers_group() {
        let json: Value = serde_json::from_str(PAGE).expect("json");
        let sensors = parse_lhm_data(&json);
        assert_eq!(power_of(&sensors), (Some(23.5), Some(41.0)));
    }

    #[test]
    fn a_zero_or_missing_value_gives_no_watts() {
        let json: Value = serde_json::from_str(r#"{"Text":"Sensor","Children":[]}"#).expect("json");
        assert_eq!(power_of(&parse_lhm_data(&json)), (None, None));
        let zero: Value = serde_json::from_str(
            r#"{"Text":"Machine","Children":[{"Text":"Powers","Children":[{"Text":"Package","Value":"0 W"}]}]}"#,
        )
        .expect("json");
        assert_eq!(power_of(&parse_lhm_data(&zero)), (None, None));
    }
}
