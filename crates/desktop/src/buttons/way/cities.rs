//! The cities of "Time in a city": a table of about 120 cities of all continents,
//! each with its time zone, and each capital of a large country among them. The
//! field finds a city while it is typed, and also takes a zone's own name such as
//! `America/Denver`. No library: the table is the list.

/// A city and its time zone name (as the host reads it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct City {
    pub name: &'static str,
    pub zone: &'static str,
}

/// The most cities the field lists under it.
pub const SHOWN: usize = 6;

pub const CITIES: &[City] = &[
    // Europe
    City {
        name: "London",
        zone: "Europe/London",
    },
    City {
        name: "Dublin",
        zone: "Europe/Dublin",
    },
    City {
        name: "Lisbon",
        zone: "Europe/Lisbon",
    },
    City {
        name: "Paris",
        zone: "Europe/Paris",
    },
    City {
        name: "Madrid",
        zone: "Europe/Madrid",
    },
    City {
        name: "Berlin",
        zone: "Europe/Berlin",
    },
    City {
        name: "Rome",
        zone: "Europe/Rome",
    },
    City {
        name: "Amsterdam",
        zone: "Europe/Amsterdam",
    },
    City {
        name: "Brussels",
        zone: "Europe/Brussels",
    },
    City {
        name: "Vienna",
        zone: "Europe/Vienna",
    },
    City {
        name: "Zurich",
        zone: "Europe/Zurich",
    },
    City {
        name: "Stockholm",
        zone: "Europe/Stockholm",
    },
    City {
        name: "Oslo",
        zone: "Europe/Oslo",
    },
    City {
        name: "Copenhagen",
        zone: "Europe/Copenhagen",
    },
    City {
        name: "Helsinki",
        zone: "Europe/Helsinki",
    },
    City {
        name: "Warsaw",
        zone: "Europe/Warsaw",
    },
    City {
        name: "Prague",
        zone: "Europe/Prague",
    },
    City {
        name: "Budapest",
        zone: "Europe/Budapest",
    },
    City {
        name: "Athens",
        zone: "Europe/Athens",
    },
    City {
        name: "Bucharest",
        zone: "Europe/Bucharest",
    },
    City {
        name: "Sofia",
        zone: "Europe/Sofia",
    },
    City {
        name: "Istanbul",
        zone: "Europe/Istanbul",
    },
    City {
        name: "Kyiv",
        zone: "Europe/Kyiv",
    },
    City {
        name: "Moscow",
        zone: "Europe/Moscow",
    },
    City {
        name: "Reykjavik",
        zone: "Atlantic/Reykjavik",
    },
    City {
        name: "Azores",
        zone: "Atlantic/Azores",
    },
    // Africa
    City {
        name: "Casablanca",
        zone: "Africa/Casablanca",
    },
    City {
        name: "Lagos",
        zone: "Africa/Lagos",
    },
    City {
        name: "Accra",
        zone: "Africa/Accra",
    },
    City {
        name: "Kinshasa",
        zone: "Africa/Kinshasa",
    },
    City {
        name: "Cairo",
        zone: "Africa/Cairo",
    },
    City {
        name: "Algiers",
        zone: "Africa/Algiers",
    },
    City {
        name: "Nairobi",
        zone: "Africa/Nairobi",
    },
    City {
        name: "Addis Ababa",
        zone: "Africa/Addis_Ababa",
    },
    City {
        name: "Johannesburg",
        zone: "Africa/Johannesburg",
    },
    City {
        name: "Maputo",
        zone: "Africa/Maputo",
    },
    // Middle East and Asia
    City {
        name: "Riyadh",
        zone: "Asia/Riyadh",
    },
    City {
        name: "Doha",
        zone: "Asia/Qatar",
    },
    City {
        name: "Dubai",
        zone: "Asia/Dubai",
    },
    City {
        name: "Tehran",
        zone: "Asia/Tehran",
    },
    City {
        name: "Baghdad",
        zone: "Asia/Baghdad",
    },
    City {
        name: "Jerusalem",
        zone: "Asia/Jerusalem",
    },
    City {
        name: "Kabul",
        zone: "Asia/Kabul",
    },
    City {
        name: "Karachi",
        zone: "Asia/Karachi",
    },
    City {
        name: "New Delhi",
        zone: "Asia/Kolkata",
    },
    City {
        name: "Mumbai",
        zone: "Asia/Kolkata",
    },
    City {
        name: "Kathmandu",
        zone: "Asia/Kathmandu",
    },
    City {
        name: "Dhaka",
        zone: "Asia/Dhaka",
    },
    City {
        name: "Colombo",
        zone: "Asia/Colombo",
    },
    City {
        name: "Yangon",
        zone: "Asia/Yangon",
    },
    City {
        name: "Bangkok",
        zone: "Asia/Bangkok",
    },
    City {
        name: "Hanoi",
        zone: "Asia/Bangkok",
    },
    City {
        name: "Ho Chi Minh City",
        zone: "Asia/Ho_Chi_Minh",
    },
    City {
        name: "Jakarta",
        zone: "Asia/Jakarta",
    },
    City {
        name: "Kuala Lumpur",
        zone: "Asia/Kuala_Lumpur",
    },
    City {
        name: "Singapore",
        zone: "Asia/Singapore",
    },
    City {
        name: "Manila",
        zone: "Asia/Manila",
    },
    City {
        name: "Hong Kong",
        zone: "Asia/Hong_Kong",
    },
    City {
        name: "Beijing",
        zone: "Asia/Shanghai",
    },
    City {
        name: "Shanghai",
        zone: "Asia/Shanghai",
    },
    City {
        name: "Taipei",
        zone: "Asia/Taipei",
    },
    City {
        name: "Seoul",
        zone: "Asia/Seoul",
    },
    City {
        name: "Tokyo",
        zone: "Asia/Tokyo",
    },
    City {
        name: "Almaty",
        zone: "Asia/Almaty",
    },
    City {
        name: "Tashkent",
        zone: "Asia/Tashkent",
    },
    City {
        name: "Ulaanbaatar",
        zone: "Asia/Ulaanbaatar",
    },
    // Oceania
    City {
        name: "Perth",
        zone: "Australia/Perth",
    },
    City {
        name: "Darwin",
        zone: "Australia/Darwin",
    },
    City {
        name: "Adelaide",
        zone: "Australia/Adelaide",
    },
    City {
        name: "Brisbane",
        zone: "Australia/Brisbane",
    },
    City {
        name: "Sydney",
        zone: "Australia/Sydney",
    },
    City {
        name: "Canberra",
        zone: "Australia/Sydney",
    },
    City {
        name: "Melbourne",
        zone: "Australia/Melbourne",
    },
    City {
        name: "Hobart",
        zone: "Australia/Hobart",
    },
    City {
        name: "Auckland",
        zone: "Pacific/Auckland",
    },
    City {
        name: "Fiji",
        zone: "Pacific/Fiji",
    },
    City {
        name: "Noumea",
        zone: "Pacific/Noumea",
    },
    City {
        name: "Port Moresby",
        zone: "Pacific/Port_Moresby",
    },
    City {
        name: "Guam",
        zone: "Pacific/Guam",
    },
    City {
        name: "Honolulu",
        zone: "Pacific/Honolulu",
    },
    City {
        name: "Apia",
        zone: "Pacific/Apia",
    },
    City {
        name: "Tongatapu",
        zone: "Pacific/Tongatapu",
    },
    City {
        name: "Kiritimati",
        zone: "Pacific/Kiritimati",
    },
    // North America and the Caribbean
    City {
        name: "Anchorage",
        zone: "America/Anchorage",
    },
    City {
        name: "Los Angeles",
        zone: "America/Los_Angeles",
    },
    City {
        name: "San Francisco",
        zone: "America/Los_Angeles",
    },
    City {
        name: "Seattle",
        zone: "America/Los_Angeles",
    },
    City {
        name: "Vancouver",
        zone: "America/Vancouver",
    },
    City {
        name: "Phoenix",
        zone: "America/Phoenix",
    },
    City {
        name: "Denver",
        zone: "America/Denver",
    },
    City {
        name: "Boise",
        zone: "America/Boise",
    },
    City {
        name: "Edmonton",
        zone: "America/Edmonton",
    },
    City {
        name: "Chicago",
        zone: "America/Chicago",
    },
    City {
        name: "Dallas",
        zone: "America/Chicago",
    },
    City {
        name: "Houston",
        zone: "America/Chicago",
    },
    City {
        name: "Winnipeg",
        zone: "America/Winnipeg",
    },
    City {
        name: "Mexico City",
        zone: "America/Mexico_City",
    },
    City {
        name: "Guatemala City",
        zone: "America/Guatemala",
    },
    City {
        name: "New York",
        zone: "America/New_York",
    },
    City {
        name: "Washington",
        zone: "America/New_York",
    },
    City {
        name: "Ottawa",
        zone: "America/Toronto",
    },
    City {
        name: "Toronto",
        zone: "America/Toronto",
    },
    City {
        name: "Montreal",
        zone: "America/Montreal",
    },
    City {
        name: "Detroit",
        zone: "America/Detroit",
    },
    City {
        name: "Atlanta",
        zone: "America/New_York",
    },
    City {
        name: "Miami",
        zone: "America/New_York",
    },
    City {
        name: "Boston",
        zone: "America/New_York",
    },
    City {
        name: "Halifax",
        zone: "America/Halifax",
    },
    City {
        name: "St. John's",
        zone: "America/St_Johns",
    },
    City {
        name: "Nuuk",
        zone: "America/Nuuk",
    },
    City {
        name: "Havana",
        zone: "America/Havana",
    },
    City {
        name: "Kingston",
        zone: "America/Jamaica",
    },
    City {
        name: "Santo Domingo",
        zone: "America/Santo_Domingo",
    },
    City {
        name: "Panama City",
        zone: "America/Panama",
    },
    // South America
    City {
        name: "Bogota",
        zone: "America/Bogota",
    },
    City {
        name: "Caracas",
        zone: "America/Caracas",
    },
    City {
        name: "Lima",
        zone: "America/Lima",
    },
    City {
        name: "Quito",
        zone: "America/Guayaquil",
    },
    City {
        name: "La Paz",
        zone: "America/La_Paz",
    },
    City {
        name: "Santiago",
        zone: "America/Santiago",
    },
    City {
        name: "Asuncion",
        zone: "America/Asuncion",
    },
    City {
        name: "Sao Paulo",
        zone: "America/Sao_Paulo",
    },
    City {
        name: "Brasilia",
        zone: "America/Sao_Paulo",
    },
    City {
        name: "Manaus",
        zone: "America/Manaus",
    },
    City {
        name: "Buenos Aires",
        zone: "America/Argentina/Buenos_Aires",
    },
    City {
        name: "Montevideo",
        zone: "America/Montevideo",
    },
];

/// The cities whose name or zone has `query` in it, the names that start with it
/// first, at most `SHOWN`. An empty query finds none.
pub fn find(query: &str) -> Vec<City> {
    let words = query.trim().to_lowercase();
    if words.is_empty() {
        return Vec::new();
    }
    let mut starts: Vec<City> = Vec::new();
    let mut inside: Vec<City> = Vec::new();
    for city in CITIES {
        let name = city.name.to_lowercase();
        if name.starts_with(&words) {
            starts.push(*city);
        } else if name.contains(&words) || city.zone.to_lowercase().contains(&words) {
            inside.push(*city);
        }
    }
    starts.extend(inside);
    starts.truncate(SHOWN);
    starts
}

/// The zone a typed text names when it is a zone's own name: one to three parts of
/// letters, digits, `_`, `+` and `-`, joined by `/`, as the host reads a zone.
pub fn typed_zone(text: &str) -> Option<String> {
    let text = text.trim();
    let parts: Vec<&str> = text.split('/').collect();
    let plain = |part: &&str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'+' | b'-'))
    };
    (text.contains('/')
        && text.chars().count() <= 64
        && (1..=3).contains(&parts.len())
        && parts.iter().all(plain))
    .then(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Each zone has the form the host takes: 1 to 3 parts of plain letters, joined by `/`.
    #[test]
    fn every_zone_has_the_form_the_host_takes() {
        for city in CITIES {
            assert_eq!(
                typed_zone(city.zone).as_deref(),
                Some(city.zone),
                "{} has a zone the host would refuse",
                city.name
            );
        }
    }

    /// No city name stands twice, and every city has a name and a zone.
    #[test]
    fn no_name_stands_twice() {
        let mut names = HashSet::new();
        for city in CITIES {
            assert!(!city.name.trim().is_empty());
            assert!(names.insert(city.name), "{} is listed twice", city.name);
        }
        assert!(CITIES.len() >= 110, "about 120 cities: {}", CITIES.len());
    }

    /// Each continent has cities, and the capitals of the large countries are among them.
    #[test]
    fn every_continent_and_the_large_capitals_are_there() {
        for prefix in [
            "Europe/",
            "Africa/",
            "Asia/",
            "Australia/",
            "Pacific/",
            "America/",
        ] {
            assert!(
                CITIES.iter().any(|city| city.zone.starts_with(prefix)),
                "no city in {prefix}"
            );
        }
        for capital in [
            "Washington",
            "Ottawa",
            "Brasilia",
            "Canberra",
            "Beijing",
            "New Delhi",
            "Tokyo",
            "Moscow",
            "Cairo",
            "Buenos Aires",
        ] {
            assert!(CITIES.iter().any(|city| city.name == capital), "{capital}");
        }
    }

    #[test]
    fn typing_finds_the_names_that_start_with_it_first() {
        let found: Vec<&str> = find("par").iter().map(|city| city.name).collect();
        assert_eq!(found, ["Paris"]);
        let tokyo = find("tok");
        assert_eq!(tokyo.first().map(|city| city.name), Some("Tokyo"));
        assert!(find("").is_empty());
        assert!(find("   ").is_empty());
        assert!(find("zzqqxx").is_empty());
    }

    #[test]
    fn at_most_six_cities_are_listed() {
        assert!(find("a").len() <= SHOWN);
        assert_eq!(find("a").len(), SHOWN);
    }

    #[test]
    fn a_zones_own_name_is_taken_when_it_has_the_form() {
        assert_eq!(
            typed_zone("America/Denver").as_deref(),
            Some("America/Denver")
        );
        assert_eq!(typed_zone("Denver"), None);
        assert_eq!(typed_zone("a/b/c/d"), None);
        assert_eq!(typed_zone("America/"), None);
        assert_eq!(typed_zone("Europe/Paris!"), None);
    }
}
