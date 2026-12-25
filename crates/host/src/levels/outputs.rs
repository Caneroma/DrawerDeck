//! The sound server's outputs, read from `pactl list sinks` and `pactl info`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Available,
    NotAvailable,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub name: String,
    pub description: String,
    pub kind: String,
    pub availability: Availability,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sink {
    pub name: String,
    pub description: String,
    pub form_factor: String,
    pub bus: String,
    pub icon_name: String,
    pub ports: Vec<Port>,
    pub active_port: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outputs {
    pub default: Option<String>,
    pub sinks: Vec<Sink>,
}

/// The sinks of `pactl list sinks`. A sink's name, description, active port and
/// the properties the labels use; each port with its type and availability.
pub fn parse_sinks(text: &str) -> Vec<Sink> {
    let mut sinks: Vec<Sink> = Vec::new();
    let mut section = Section::None;
    for line in text.lines() {
        if line.starts_with("Sink #") {
            sinks.push(Sink {
                name: String::new(),
                description: String::new(),
                form_factor: String::new(),
                bus: String::new(),
                icon_name: String::new(),
                ports: Vec::new(),
                active_port: None,
            });
            section = Section::None;
            continue;
        }
        let Some(sink) = sinks.last_mut() else {
            continue;
        };
        if let Some(rest) = line.strip_prefix("\t\t") {
            match section {
                Section::Ports => {
                    if let Some(port) = parse_port(rest) {
                        sink.ports.push(port);
                    }
                }
                Section::Properties => {
                    if let Some((key, value)) = rest.split_once(" = ") {
                        let value = value.trim().trim_matches('"');
                        match key.trim() {
                            "device.form_factor" => sink.form_factor = value.to_string(),
                            "device.bus" => sink.bus = value.to_string(),
                            "device.icon_name" => sink.icon_name = value.to_string(),
                            _ => {}
                        }
                    }
                }
                Section::None => {}
            }
        } else if let Some(rest) = line.strip_prefix('\t') {
            section = Section::None;
            if rest == "Ports:" {
                section = Section::Ports;
            } else if rest == "Properties:" {
                section = Section::Properties;
            } else if let Some(value) = rest.strip_prefix("Name: ") {
                sink.name = value.trim().to_string();
            } else if let Some(value) = rest.strip_prefix("Description: ") {
                sink.description = value.trim().to_string();
            } else if let Some(value) = rest.strip_prefix("Active Port: ") {
                sink.active_port = Some(value.trim().to_string());
            }
        }
    }
    sinks.retain(|sink| !sink.name.is_empty());
    sinks
}

#[derive(Clone, Copy)]
enum Section {
    None,
    Ports,
    Properties,
}

/// One port line, `name: Description (type: Type, priority: N, availability)`.
fn parse_port(text: &str) -> Option<Port> {
    let (name, rest) = text.split_once(": ")?;
    // The details are the last bracket that starts with the type: a description may have brackets of its own.
    let (description, details) = match rest.rfind(" (type: ") {
        Some(at) => (&rest[..at], rest[at + 2..].trim_end_matches(')')),
        None => match rest.split_once(" (") {
            Some((description, details)) => (description, details.trim_end_matches(')')),
            None => (rest, ""),
        },
    };
    let kind = details
        .split(", ")
        .find_map(|part| part.strip_prefix("type: "))
        .unwrap_or("")
        .to_string();
    let availability = if details.contains("not available") {
        Availability::NotAvailable
    } else if details.split(", ").any(|part| part == "available") {
        Availability::Available
    } else {
        Availability::Unknown
    };
    Some(Port {
        name: name.trim().to_string(),
        description: description.trim().to_string(),
        kind,
        availability,
    })
}

/// The name of the default sink, from `pactl info`.
pub fn parse_default_sink(text: &str) -> Option<String> {
    text.lines()
        .find_map(|line| line.strip_prefix("Default Sink: "))
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
}

#[cfg(test)]
#[path = "outputs_tests.rs"]
mod tests;
