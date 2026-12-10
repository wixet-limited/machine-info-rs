#![warn(rustdoc::invalid_rust_codeblocks)]
#![warn(missing_docs)]
#![warn(rustdoc::missing_crate_level_docs)]

//! Collect hardware information and monitor system and per-process resource usage.
//! CPU and memory monitoring use Linux procfs. NVIDIA GPU monitoring uses NVML.
#[cfg(target_os = "linux")]
mod amd;
mod machine;
mod model;
mod monitor;

#[cfg(feature = "v4l")]
pub mod camera;

pub use machine::Machine;
pub use model::{
    Camera, Disk, DiskUsage, GraphicCard, GraphicsProcessUtilization, GraphicsUsage, NvidiaInfo,
    Process, Processor, SystemInfo, SystemStatus,
};
