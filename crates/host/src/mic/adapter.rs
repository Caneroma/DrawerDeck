//! Which adapter a microphone is connected to, as Windows names it. A Bluetooth adapter's id
//! names the enumerator `bthhfenum` or `bthle...` after `?\`. Pure: the text comes from Windows.

/// What the adapter of a microphone is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adapter {
    Bluetooth,
    Other,
}

/// The adapter of a microphone from the id Windows gives its connector, such as
/// `{2}.\\?\hdaudio#...`. Nothing readable counts as Bluetooth, the safe side.
pub fn adapter_of(id: Option<&str>) -> Adapter {
    // The enumerator is the word after the `?\` of the device path, up to the next `#`.
    let Some(path) = id.and_then(|id| id.split_once("?\\")).map(|(_, path)| path) else {
        return Adapter::Bluetooth;
    };
    let enumerator = path.split('#').next().unwrap_or_default().trim();
    if enumerator.is_empty() || enumerator.to_ascii_lowercase().starts_with("bth") {
        Adapter::Bluetooth
    } else {
        Adapter::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bluetooth_enumerator_is_bluetooth() {
        assert_eq!(
            adapter_of(Some(r"{2}.\\?\bthhfenum#{0000}")),
            Adapter::Bluetooth
        );
        assert_eq!(
            adapter_of(Some(r"{2}.\\?\BTHLEDevice#x")),
            Adapter::Bluetooth
        );
    }

    #[test]
    fn another_enumerator_is_another_adapter() {
        assert_eq!(adapter_of(Some(r"{2}.\\?\hdaudio#{x}")), Adapter::Other);
        assert_eq!(adapter_of(Some(r"{2}.\\?\usb#vid_046d")), Adapter::Other);
    }

    #[test]
    fn what_cannot_be_read_is_bluetooth() {
        assert_eq!(adapter_of(None), Adapter::Bluetooth);
        assert_eq!(adapter_of(Some("{2}.nothing here")), Adapter::Bluetooth);
        assert_eq!(adapter_of(Some(r"{2}.\\?\#empty")), Adapter::Bluetooth);
    }
}
