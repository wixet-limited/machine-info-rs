use serde::{Deserialize, Serialize};

/// Disk capacity and usage.
#[derive(Deserialize, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsage {
    /// Name of the disk
    pub name: String,
    /// Total bytes used
    pub used: u64,
    /// Total disk capacity
    pub total: u64,
}

/// Process usage
#[derive(Deserialize, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Process {
    /// Process ID.
    pub pid: i32,
    /// CPU usage as a percentage of one logical CPU. Can exceed 100%.
    pub cpu: f64,
}

/// Graphic card usage by process
#[derive(Deserialize, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsProcessUtilization {
    /// Process ID.
    pub pid: u32,
    /// GPU compute utilization as a percentage.
    pub gpu: u32,
    /// GPU memory utilization as a percentage.
    pub memory: u32,
    /// Gpu encoder utilization as percentage
    pub encoder: u32,
    /// Gpu decoder utilization as percentage
    pub decoder: u32,
}

/// Graphic card usage summary
#[derive(Deserialize, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsUsage {
    /// Graphic card id
    pub id: String,
    /// Memory utilization as percentage
    pub memory_usage: u32,
    /// Used video memory in bytes.
    pub memory_used: u64,
    /// Gpu encoder utilization as percentage
    pub encoder: u32,
    /// Gpu decoder utilization as percentage
    pub decoder: u32,
    /// Gpu utilization as percentage
    pub gpu: u32,
    /// Gpu temperature
    pub temperature: u32,
    /// Latest buffered GPU utilization samples, one per process.
    pub processes: Vec<GraphicsProcessUtilization>,
}

/// System global utilization
#[derive(Deserialize, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SystemStatus {
    /// Memory used in KiB, saturated at `i32::MAX`.
    pub memory: i32,
    /// Total CPU used as percentage
    pub cpu: i32,
}

/// Summary of the system
#[derive(Deserialize, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    /// Operating system name
    pub os_name: String,
    /// Running kernel version
    pub kernel_version: String,
    /// Operating system version
    pub os_version: String,
    /// System hostname
    pub hostname: String,
    /// Distribution id like ubuntu, neon, raspbian...
    pub distribution: String,
    /// Total RAM in bytes.
    pub memory: u64,
    /// Microprocessor description
    pub processor: Processor,
    /// Total amount of processors
    pub total_processors: usize,
    /// List of graphic cards
    pub graphics: Vec<GraphicCard>,
    /// List of available disks
    pub disks: Vec<Disk>,
    /// List of available cameras
    pub cameras: Vec<Camera>,
    /// Nvidia driver info
    pub nvidia: Option<NvidiaInfo>,
    /// Whether the conventional Linux render node `/dev/dri/renderD128` exists.
    pub vaapi: bool,
    /// Machine model. Some machines has special models like rpi
    pub model: Option<String>,
}

/// Information about microprocessor
#[derive(Deserialize, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Processor {
    /// Processor clock speed
    pub frequency: u64,
    /// Processor vendor
    pub vendor: String,
    /// Processor brand
    pub brand: String,
}

/// Information about a graphic card
#[derive(Deserialize, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GraphicCard {
    /// Device id
    pub id: String,
    /// Device name.
    pub name: String,
    /// Device brand
    pub brand: String,
    /// Total video memory in bytes.
    pub memory: u64,
    /// Device temperature
    pub temperature: u32,
}

/// Information about a hard disk
#[derive(Deserialize, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    /// Disk name
    pub name: String,
    /// Filesystem
    pub fs: String,
    /// Storage type (ssd, hd...)
    pub storage_type: String,
    /// Where it is mounted
    pub mount_point: String,
    /// Available space
    pub available: u64,
    /// Total size
    pub size: u64,
}

/// Connected camera information
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Camera {
    /// The camera name
    pub name: String,
    /// Camera path like /dev/video0
    pub path: String,
}

/// Nvidia drivers configuration
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NvidiaInfo {
    /// Nvidia drivers
    pub driver_version: String,
    /// NVML version
    pub nvml_version: String,
    /// Cuda version
    pub cuda_version: i32,
}
