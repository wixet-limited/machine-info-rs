//! Video4Linux camera enumeration.

use crate::model::Camera;
use std::{fs, path::Path};

/// Lists Video4Linux device nodes and their names when available.
///
/// ```
/// use machine_info::camera::list_cameras;
///
/// println!("{:?}", list_cameras());
/// ```
pub fn list_cameras() -> Vec<Camera> {
    scan(Path::new("/dev"), Path::new("/sys/class/video4linux"))
}

fn scan(devices: &Path, sysfs: &Path) -> Vec<Camera> {
    let Ok(entries) = fs::read_dir(devices) else {
        return Vec::new();
    };
    let mut cameras: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let file_name = entry.file_name();
            let file_name = file_name.to_str()?;
            let suffix = file_name.strip_prefix("video")?;
            if !suffix.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let index = suffix.parse::<u32>().ok()?;
            let name = fs::read_to_string(sysfs.join(file_name).join("name"))
                .ok()
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| "Unknown".to_owned());
            let path = entry.path().to_string_lossy().into_owned();
            Some((index, Camera { name, path }))
        })
        .collect();
    cameras.sort_unstable_by_key(|(index, _)| *index);
    cameras.into_iter().map(|(_, camera)| camera).collect()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    #[test]
    fn lists_numbered_devices_with_or_without_readable_names() {
        let root = tempfile::tempdir().unwrap();
        let devices = root.path().join("dev");
        let sysfs = root.path().join("sysfs");
        assert!(scan(&devices, &sysfs).is_empty());

        fs::create_dir(&devices).unwrap();
        for name in [
            "video10",
            "video2",
            "video",
            "video+3",
            "videoinvalid",
            "other",
        ] {
            fs::write(devices.join(name), "").unwrap();
        }
        fs::write(devices.join(OsStr::from_bytes(b"video\xff")), "").unwrap();
        fs::create_dir_all(sysfs.join("video2")).unwrap();
        fs::write(sysfs.join("video2/name"), "  USB Camera\n").unwrap();

        let cameras = scan(&devices, &sysfs);
        assert_eq!(cameras.len(), 2);
        assert_eq!(cameras[0].name, "USB Camera");
        assert!(cameras[0].path.ends_with("/video2"));
        assert_eq!(cameras[1].name, "Unknown");
        assert!(cameras[1].path.ends_with("/video10"));
    }
}
