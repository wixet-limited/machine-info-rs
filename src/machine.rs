use crate::model::{
    Disk, GraphicCard, GraphicsProcessUtilization, GraphicsUsage, NvidiaInfo, Process, Processor,
    SystemInfo, SystemStatus,
};
use crate::monitor::Monitor;
use anyhow::Result;
use log::debug;
use nvml_wrapper::struct_wrappers::device::ProcessUtilizationSample;
use nvml_wrapper::{enum_wrappers::device::TemperatureSensor, error::NvmlError, Device, Nvml};
use nvml_wrapper_sys::bindings::{nvmlMemory_t, nvmlReturn_enum_NVML_SUCCESS};
use std::cmp::Reverse;
use std::path::Path;
use sysinfo::{
    CpuRefreshKind, DiskKind, DiskRefreshKind, Disks, MemoryRefreshKind, RefreshKind, System,
};

#[cfg(feature = "v4l")]
use crate::camera::list_cameras;

#[cfg(not(feature = "v4l"))]
fn list_cameras() -> Vec<crate::model::Camera> {
    Vec::new()
}

/// Reports machine information and monitors CPU, memory and NVIDIA GPUs.
/// On Linux, system information also includes AMD PCI GPUs.
pub struct Machine {
    monitor: Monitor,
    nvml: Option<Nvml>,
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

impl Machine {
    /// Creates a monitor. NVIDIA metrics are available when NVML initializes successfully.
    ///
    /// ```
    /// use machine_info::Machine;
    ///
    /// let machine = Machine::new();
    /// ```
    pub fn new() -> Self {
        let nvml = Nvml::init()
            .inspect_err(|error| debug!("NVIDIA NVML unavailable: {error}"))
            .ok();
        Self {
            monitor: Monitor::default(),
            nvml,
        }
    }

    /// Retrieves operating system and hardware information.
    ///
    /// Unavailable strings are empty and unavailable numeric readings are zero.
    ///
    /// ```
    /// use machine_info::Machine;
    ///
    /// let mut machine = Machine::new();
    /// println!("{:?}", machine.system_info());
    /// ```
    pub fn system_info(&mut self) -> SystemInfo {
        let sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing().with_frequency())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        )
        .inspect_err(|error| debug!("CPU and RAM information unavailable: {error}"))
        .ok();
        let cpu = sys.as_ref().and_then(|sys| sys.cpus().first());
        let processor = Processor {
            frequency: cpu.map_or(0, |cpu| cpu.frequency()),
            vendor: cpu.map_or("", |cpu| cpu.vendor_id()).to_owned(),
            brand: cpu.map_or("", |cpu| cpu.brand()).to_owned(),
        };

        let disks = Disks::new_with_refreshed_list_specifics(
            DiskRefreshKind::nothing().with_kind().with_storage(),
        )
        .inspect_err(|error| debug!("Disk information unavailable: {error}"))
        .iter()
        .flatten()
        .map(|disk| Disk {
            name: disk.name().to_string_lossy().into_owned(),
            fs: disk.file_system().to_string_lossy().into_owned(),
            storage_type: match disk.kind() {
                DiskKind::HDD => "HDD",
                DiskKind::SSD => "SSD",
                _ => "Unknown",
            }
            .to_owned(),
            available: disk.available_space(),
            size: disk.total_space(),
            mount_point: disk.mount_point().to_string_lossy().into_owned(),
        })
        .collect();

        let mut graphics: Vec<_> = self
            .nvidia_devices()
            .map(|(id, device)| {
                let (memory, _) = nvidia_memory(&device);
                GraphicCard {
                    id,
                    name: device.name().unwrap_or_else(|_| "NVIDIA GPU".to_owned()),
                    brand: device
                        .brand()
                        .map_or_else(|_| "Unknown".to_owned(), |brand| format!("{brand:?}")),
                    memory,
                    temperature: device
                        .temperature(TemperatureSensor::Gpu)
                        .unwrap_or_default(),
                }
            })
            .collect();

        #[cfg(target_os = "linux")]
        graphics.extend(crate::amd::cards(Path::new("/sys/bus/pci/devices")));

        let nvidia = self.nvml.as_ref().map(|nvml| NvidiaInfo {
            driver_version: nvml.sys_driver_version().unwrap_or_default(),
            nvml_version: nvml.sys_nvml_version().unwrap_or_default(),
            cuda_version: nvml.sys_cuda_driver_version().unwrap_or_default(),
        });

        let model = std::fs::read_to_string("/sys/firmware/devicetree/base/model")
            .ok()
            .map(|model| model.trim_end_matches('\0').trim().to_owned())
            .filter(|model| !model.is_empty());

        SystemInfo {
            os_name: System::name().unwrap_or_default(),
            kernel_version: System::kernel_version().unwrap_or_default(),
            os_version: System::os_version().unwrap_or_default(),
            distribution: System::distribution_id(),
            hostname: System::host_name().unwrap_or_default(),
            memory: sys.as_ref().map_or(0, System::total_memory),
            total_processors: sys.as_ref().map_or(0, |sys| sys.cpus().len()),
            nvidia,
            vaapi: Path::new("/dev/dri/renderD128").exists(),
            processor,
            graphics,
            disks,
            cameras: list_cameras(),
            model,
        }
    }

    fn nvidia_devices(&self) -> impl Iterator<Item = (String, Device<'_>)> {
        self.nvml.iter().flat_map(|nvml| {
            let count = nvml
                .device_count()
                .inspect_err(|error| debug!("NVIDIA GPU count unavailable: {error}"))
                .unwrap_or_default();
            (0..count).filter_map(|index| {
                let device = nvml
                    .device_by_index(index)
                    .inspect_err(|error| debug!("NVIDIA GPU {index} unavailable: {error}"))
                    .ok()?;
                let id = device
                    .uuid()
                    .inspect_err(|error| debug!("NVIDIA GPU {index} UUID unavailable: {error}"))
                    .ok()?;
                Some((id, device))
            })
        })
    }

    /// Returns live NVIDIA GPU metrics from NVML. Unavailable metrics are reported as zero.
    /// Process metrics use the most recent buffered sample for each PID.
    ///
    /// ```
    /// use machine_info::Machine;
    ///
    /// let machine = Machine::new();
    /// println!("{:?}", machine.graphics_status());
    /// ```
    pub fn graphics_status(&self) -> Vec<GraphicsUsage> {
        self.nvidia_devices()
            .map(|(id, device)| {
                let utilization = device.utilization_rates().ok();
                let samples = device.process_utilization_stats(None).unwrap_or_default();
                let (_, memory_used) = nvidia_memory(&device);

                GraphicsUsage {
                    id,
                    memory_used,
                    encoder: device
                        .encoder_utilization()
                        .map_or(0, |rate| rate.utilization),
                    decoder: device
                        .decoder_utilization()
                        .map_or(0, |rate| rate.utilization),
                    gpu: utilization.as_ref().map_or(0, |rate| rate.gpu),
                    memory_usage: utilization.as_ref().map_or(0, |rate| rate.memory),
                    temperature: device
                        .temperature(TemperatureSensor::Gpu)
                        .unwrap_or_default(),
                    processes: latest_process_utilization(samples),
                }
            })
            .collect()
    }

    /// Starts sampling CPU usage for a Linux process. Returns an error if its PID is invalid
    /// or its statistics cannot be read.
    ///
    /// ```no_run
    /// use machine_info::Machine;
    ///
    /// let mut machine = Machine::new();
    /// machine.track_process(std::process::id() as i32)?;
    /// # Ok::<(), anyhow::Error>(())
    /// ```
    pub fn track_process(&mut self, pid: i32) -> Result<()> {
        self.monitor.track_process(pid)
    }

    /// Stops tracking a process. Calling this with an untracked PID has no effect.
    ///
    /// ```
    /// use machine_info::Machine;
    ///
    /// let mut machine = Machine::new();
    /// machine.untrack_process(std::process::id() as i32);
    /// ```
    pub fn untrack_process(&mut self, pid: i32) {
        self.monitor.untrack_process(pid);
    }

    /// Returns CPU usage for tracked processes since their preceding sample.
    ///
    /// One fully utilized logical CPU is 100%. Multithreaded processes can exceed 100%.
    /// Processes whose statistics cannot be read, or whose PID has been reused, are removed.
    ///
    /// ```no_run
    /// use machine_info::Machine;
    ///
    /// let mut machine = Machine::new();
    /// machine.track_process(std::process::id() as i32)?;
    /// println!("{:?}", machine.processes_status());
    /// # Ok::<(), anyhow::Error>(())
    /// ```
    pub fn processes_status(&mut self) -> Vec<Process> {
        self.monitor.next_processes()
    }

    /// Returns global Linux CPU and memory usage.
    ///
    /// CPU usage is zero on the first successful call and is measured between calls thereafter.
    /// Memory usage is reported in KiB and saturates at `i32::MAX`.
    ///
    /// ```no_run
    /// use machine_info::Machine;
    ///
    /// let mut machine = Machine::new();
    /// println!("{:?}", machine.system_status()?);
    /// # Ok::<(), anyhow::Error>(())
    /// ```
    pub fn system_status(&mut self) -> Result<SystemStatus> {
        self.monitor.next()
    }
}

fn nvidia_memory(device: &Device<'_>) -> (u64, u64) {
    match device.memory_info() {
        Ok(memory) => (
            memory.total.saturating_sub(memory.reserved),
            memory.used.saturating_sub(memory.reserved),
        ),
        Err(
            NvmlError::FailedToLoadSymbol(_)
            | NvmlError::FunctionNotFound
            | NvmlError::NotSupported,
        ) => {
            let Ok(read_memory) = device.nvml().lib().nvmlDeviceGetMemoryInfo.as_ref() else {
                return (0, 0);
            };
            let mut memory = nvmlMemory_t {
                total: 0,
                free: 0,
                used: 0,
            };
            // SAFETY: The function and device handle belong to the same live NVML instance.
            // The output pointer is writable for the duration of the call.
            let status = unsafe { read_memory(device.handle(), &mut memory) };
            if status == nvmlReturn_enum_NVML_SUCCESS {
                (memory.total, memory.used)
            } else {
                (0, 0)
            }
        }
        Err(_) => (0, 0),
    }
}

fn latest_process_utilization(
    mut samples: Vec<ProcessUtilizationSample>,
) -> Vec<GraphicsProcessUtilization> {
    samples.sort_unstable_by_key(|sample| (sample.pid, Reverse(sample.timestamp)));
    samples.dedup_by_key(|sample| sample.pid);
    samples
        .into_iter()
        .map(|sample| GraphicsProcessUtilization {
            pid: sample.pid,
            gpu: sample.sm_util,
            memory: sample.mem_util,
            encoder: sample.enc_util,
            decoder: sample.dec_util,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_latest_nvidia_sample_per_process() {
        let sample = |pid, timestamp, sm_util| ProcessUtilizationSample {
            pid,
            timestamp,
            sm_util,
            mem_util: 0,
            enc_util: 0,
            dec_util: 0,
        };
        let processes = latest_process_utilization(vec![
            sample(9, 20, 23),
            sample(7, 40, 58),
            sample(7, 10, 12),
            sample(9, 45, 37),
        ]);
        let readings: Vec<_> = processes
            .iter()
            .map(|process| (process.pid, process.gpu))
            .collect();
        assert_eq!(readings, [(7, 58), (9, 37)]);
    }
}
