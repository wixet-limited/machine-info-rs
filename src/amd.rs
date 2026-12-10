use crate::model::GraphicCard;
use std::{fs, path::Path};

const AMD_VENDOR_ID: u32 = 0x1002;
const DISPLAY_CLASS: u32 = 0x03;

pub(crate) fn cards(pci_devices: &Path) -> Vec<GraphicCard> {
    let Ok(devices) = fs::read_dir(pci_devices) else {
        return Vec::new();
    };

    let mut cards: Vec<_> = devices
        .flatten()
        .filter_map(|entry| card(&entry.path()))
        .collect();
    cards.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    cards
}

fn card(device: &Path) -> Option<GraphicCard> {
    if read_hex(&device.join("vendor"))? != AMD_VENDOR_ID
        || read_hex(&device.join("class"))? >> 16 != DISPLAY_CLASS
    {
        return None;
    }

    let id = device.file_name()?.to_str()?.to_owned();
    let name = fs::read_to_string(device.join("product_name"))
        .ok()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| match read_hex(&device.join("device")) {
            Some(device_id) => format!("AMD GPU ({AMD_VENDOR_ID:04x}:{device_id:04x})"),
            None => "AMD GPU".to_owned(),
        });
    let memory = fs::read_to_string(device.join("mem_info_vram_total"))
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or_default();

    Some(GraphicCard {
        id,
        name,
        brand: "AMD".to_owned(),
        memory,
        temperature: temperature(device).unwrap_or_default(),
    })
}

fn read_hex(path: &Path) -> Option<u32> {
    let value = fs::read_to_string(path).ok()?;
    u32::from_str_radix(value.trim().strip_prefix("0x")?, 16).ok()
}

fn temperature(device: &Path) -> Option<u32> {
    fs::read_dir(device.join("hwmon"))
        .ok()?
        .flatten()
        .find_map(|sensor| {
            let value = fs::read_to_string(sensor.path().join("temp1_input")).ok()?;
            let millidegrees: u32 = value.trim().parse().ok()?;
            Some(millidegrees / 1000)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, os::unix::fs::symlink, process, time::SystemTime};

    #[test]
    fn detects_amd_display_devices_even_without_driver_attributes() {
        let timestamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().join(format!("machine-info-pci-{}-{timestamp}", process::id()));
        fs::create_dir(&root).unwrap();
        let pci_devices = root.join("pci");
        assert!(cards(&pci_devices).is_empty());
        fs::create_dir(&pci_devices).unwrap();

        let navi = root.join("navi");
        fs::create_dir(&navi).unwrap();
        fs::write(navi.join("vendor"), "0x1002\n").unwrap();
        fs::write(navi.join("class"), "0x030000\n").unwrap();
        fs::write(navi.join("device"), "0x7480\n").unwrap();
        symlink(&navi, pci_devices.join("0000:03:00.0")).unwrap();

        let secondary = pci_devices.join("0000:05:00.0");
        fs::create_dir_all(secondary.join("hwmon/hwmon0")).unwrap();
        fs::write(secondary.join("vendor"), "0x1002\n").unwrap();
        fs::write(secondary.join("class"), "0x030200\n").unwrap();
        fs::write(secondary.join("product_name"), " Radeon Pro \n").unwrap();
        fs::write(secondary.join("mem_info_vram_total"), "8589934592\n").unwrap();
        fs::write(secondary.join("hwmon/hwmon0/temp1_input"), "47500\n").unwrap();

        let audio = pci_devices.join("0000:03:00.1");
        fs::create_dir(&audio).unwrap();
        fs::write(audio.join("vendor"), "0x1002\n").unwrap();
        fs::write(audio.join("class"), "0x040300\n").unwrap();

        let nvidia = pci_devices.join("0000:04:00.0");
        fs::create_dir(&nvidia).unwrap();
        fs::write(nvidia.join("vendor"), "0x10de\n").unwrap();
        fs::write(nvidia.join("class"), "0x030000\n").unwrap();

        let detected = cards(&pci_devices);
        fs::remove_dir_all(&root).unwrap();

        assert_eq!(detected.len(), 2);
        assert_eq!(detected[0].id, "0000:03:00.0");
        assert_eq!(detected[0].name, "AMD GPU (1002:7480)");
        assert_eq!(detected[0].brand, "AMD");
        assert_eq!(detected[0].memory, 0);
        assert_eq!(detected[0].temperature, 0);
        assert_eq!(detected[1].id, "0000:05:00.0");
        assert_eq!(detected[1].name, "Radeon Pro");
        assert_eq!(detected[1].memory, 8_589_934_592);
        assert_eq!(detected[1].temperature, 47);
    }
}
