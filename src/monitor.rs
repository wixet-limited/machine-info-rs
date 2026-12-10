use crate::model::{Process, SystemStatus};
use anyhow::{ensure, Context, Result};
use log::debug;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::time::Instant;

#[derive(Default)]
pub(crate) struct Monitor {
    last_cpu: Option<CpuSample>,
    processes: HashMap<i32, ProcessSample>,
}

impl Monitor {
    pub(crate) fn next(&mut self) -> Result<SystemStatus> {
        let cpu = CpuSample::read(BufReader::new(File::open("/proc/stat")?))
            .context("reading /proc/stat")?;
        let memory = used_memory(BufReader::new(File::open("/proc/meminfo")?))
            .context("reading /proc/meminfo")?;
        let usage = self.last_cpu.as_ref().map_or(0, |last| cpu.usage(last));
        self.last_cpu = Some(cpu);
        Ok(SystemStatus { cpu: usage, memory })
    }

    pub(crate) fn next_processes(&mut self) -> Vec<Process> {
        let mut result = Vec::with_capacity(self.processes.len());
        self.processes
            .retain(|&pid, last| match ProcessSample::read(pid) {
                Ok(current) if current.started == last.started => {
                    result.push(Process {
                        pid,
                        cpu: current.usage(last),
                    });
                    *last = current;
                    true
                }
                Ok(_) => {
                    debug!("Removing reused PID {pid}");
                    false
                }
                Err(error) => {
                    debug!("Removing PID {pid}: {error:#}");
                    false
                }
            });
        result
    }

    pub(crate) fn track_process(&mut self, pid: i32) -> Result<()> {
        ensure!(pid > 0, "invalid PID: {pid}");
        self.processes.insert(pid, ProcessSample::read(pid)?);
        Ok(())
    }

    pub(crate) fn untrack_process(&mut self, pid: i32) {
        self.processes.remove(&pid);
    }
}

struct CpuSample {
    busy: u128,
    idle: u64,
    iowait: u64,
}

impl CpuSample {
    fn read(mut file: impl BufRead) -> Result<Self> {
        let mut line = String::new();
        file.read_line(&mut line)?;
        let mut fields = line.split_ascii_whitespace();
        ensure!(
            fields.next() == Some("cpu"),
            "missing aggregate CPU counters"
        );

        // Guest counters are already included in user and nice.
        let mut counters = [0; 8];
        for (index, counter) in counters.iter_mut().enumerate() {
            match fields.next() {
                Some(value) => *counter = value.parse::<u64>()?,
                None => ensure!(index >= 4, "incomplete aggregate CPU counters"),
            }
        }
        let [user, nice, system, idle, iowait, irq, softirq, steal] = counters;
        let busy = [user, nice, system, irq, softirq, steal]
            .into_iter()
            .map(u128::from)
            .sum();
        Ok(Self { busy, idle, iowait })
    }

    fn usage(&self, last: &Self) -> i32 {
        let (Some(busy), Some(idle)) = (
            self.busy.checked_sub(last.busy),
            self.idle.checked_sub(last.idle),
        ) else {
            return 0;
        };
        // Linux can report a decreasing I/O wait counter.
        let iowait = self.iowait.saturating_sub(last.iowait);
        (100 * busy)
            .checked_div(busy + u128::from(idle) + u128::from(iowait))
            .unwrap_or_default() as i32
    }
}

struct ProcessSample {
    ticks: u64,
    started: u64,
    sampled_at: Instant,
}

impl ProcessSample {
    fn read(pid: i32) -> Result<Self> {
        let path = format!("/proc/{pid}/stat");
        let stat = fs::read(&path).with_context(|| format!("reading {path}"))?;
        Self::parse(&stat, Instant::now()).with_context(|| format!("parsing {path}"))
    }

    fn parse(stat: &[u8], sampled_at: Instant) -> Result<Self> {
        // Field 2 (comm) can contain spaces, closing parentheses and non-UTF-8 bytes.
        let end = stat
            .iter()
            .rposition(|&byte| byte == b')')
            .context("missing process name terminator")?;
        ensure!(stat[..end].contains(&b'('), "missing process name");
        let mut fields = std::str::from_utf8(&stat[end + 1..])?.split_ascii_whitespace();
        // After comm, the first field is state (3). utime, stime and starttime are 14, 15 and 22.
        let user: u64 = fields.nth(11).context("missing utime")?.parse()?;
        let system: u64 = fields.next().context("missing stime")?.parse()?;
        let started = fields.nth(6).context("missing starttime")?.parse()?;
        let ticks = user
            .checked_add(system)
            .context("invalid process CPU counters")?;
        Ok(Self {
            ticks,
            started,
            sampled_at,
        })
    }

    fn usage(&self, last: &Self) -> f64 {
        let elapsed = self.sampled_at.saturating_duration_since(last.sampled_at);
        let ticks = self.ticks.saturating_sub(last.ticks);
        if elapsed.is_zero() || ticks == 0 {
            return 0.0;
        }

        #[cfg(target_os = "linux")]
        {
            let ticks_per_second = rustix::param::clock_ticks_per_second();
            100.0 * ticks as f64 / (elapsed.as_secs_f64() * ticks_per_second as f64)
        }
        #[cfg(not(target_os = "linux"))]
        {
            0.0
        }
    }
}

fn used_memory(file: impl BufRead) -> Result<i32> {
    let (mut total, mut available, mut free) = (None, None, None);
    let (mut buffers, mut cached, mut reclaimable) = (0, 0, 0);

    for line in file.lines() {
        let line = line?;
        let Some((field, value)) = line.split_once(':') else {
            continue;
        };
        let value = || -> Result<u64> {
            value
                .split_ascii_whitespace()
                .next()
                .with_context(|| format!("missing {field} value"))?
                .parse()
                .with_context(|| format!("invalid {field} value"))
        };
        match field {
            "MemTotal" => total = Some(value()?),
            "MemAvailable" => available = Some(value()?),
            "MemFree" => free = Some(value()?),
            "Buffers" => buffers = value()?,
            "Cached" => cached = value()?,
            "SReclaimable" => reclaimable = value()?,
            _ => {}
        }
    }

    let total = total.context("missing MemTotal")?;
    let available = match available {
        Some(available) => available,
        None => free
            .context("missing MemAvailable and MemFree")?
            .saturating_add(buffers)
            .saturating_add(cached)
            .saturating_add(reclaimable),
    };

    Ok(i32::try_from(total.saturating_sub(available)).unwrap_or(i32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_counts_guest_time_once_and_treats_io_wait_as_idle() {
        let last = CpuSample::read(&b"cpu 100  0  50  200  20  0  0  0  20  0\n"[..]).unwrap();
        let now = CpuSample::read(&b"cpu\t115  0  55  250  50  0  0  0  35  0\n"[..]).unwrap();
        assert_eq!(now.usage(&last), 20);
    }

    #[test]
    fn cpu_handles_unchanged_reset_and_decreasing_io_wait_counters() {
        let last = CpuSample::read(&b"cpu 10 0 0 10 20"[..]).unwrap();
        let reset = CpuSample::read(&b"cpu 1 0 0 1"[..]).unwrap();
        let now = CpuSample::read(&b"cpu 20 0 0 20 10"[..]).unwrap();
        assert_eq!(last.usage(&last), 0);
        assert_eq!(reset.usage(&last), 0);
        assert_eq!(now.usage(&last), 50);
    }

    #[test]
    fn cpu_rejects_malformed_stats() {
        for stat in ["", "cpu0 1 2 3 4", "cpu 1 2 3", "cpu 1 2 NaN 4"] {
            assert!(CpuSample::read(stat.as_bytes()).is_err());
        }
    }

    #[test]
    fn process_parser_reads_only_user_and_system_ticks() {
        let stat = b"42 (x ) y\n\xff) R 1 2 3 4 5 6 7 8 9 10 4294967296 12 13 14 15 16 17 18 12345";
        let sample = ProcessSample::parse(stat, Instant::now()).unwrap();
        assert_eq!(sample.ticks, 4_294_967_308);
        assert_eq!(sample.started, 12_345);
        assert!(ProcessSample::parse(b"42 (x) R 1", Instant::now()).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn process_usage_supports_subsecond_samples_and_multiple_cores() {
        let sampled_at = Instant::now();
        let ticks_per_second = rustix::param::clock_ticks_per_second();
        let last = ProcessSample {
            ticks: 50,
            started: 1,
            sampled_at,
        };
        let current = ProcessSample {
            ticks: last.ticks + ticks_per_second,
            sampled_at: sampled_at + std::time::Duration::from_millis(500),
            ..last
        };
        assert_eq!(last.usage(&last), 0.0);
        assert_eq!(current.usage(&last), 200.0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn monitor_drops_reused_pids_and_missing_processes() {
        let pid = std::process::id() as i32;
        let mut monitor = Monitor::default();
        monitor.track_process(pid).unwrap();
        let mut reused = monitor.processes.remove(&pid).unwrap();
        reused.started ^= 1;
        monitor.processes.insert(pid, reused);
        monitor
            .processes
            .insert(i32::MAX, ProcessSample::read(pid).unwrap());

        assert!(monitor.next_processes().is_empty());
        assert!(monitor.processes.is_empty());
    }

    #[test]
    fn memory_prefers_available_and_falls_back_to_legacy_counters() {
        let legacy = "MemTotal:\t1000 kB\nMemFree: 100 kB\nBuffers: 50 kB\nCached: 200 kB\nSReclaimable: 50 kB\n";
        assert_eq!(used_memory(legacy.as_bytes()).unwrap(), 600);
        let modern = format!("{legacy}MemAvailable: 600 kB\n");
        assert_eq!(used_memory(modern.as_bytes()).unwrap(), 400);
    }

    #[test]
    fn memory_saturates_large_or_inconsistent_readings() {
        assert_eq!(
            used_memory(&b"MemTotal: 4294967296 kB\nMemAvailable: 0 kB\n"[..]).unwrap(),
            i32::MAX
        );
        assert_eq!(
            used_memory(&b"MemTotal: 100 kB\nMemAvailable: 200 kB\n"[..]).unwrap(),
            0
        );
    }

    #[test]
    fn memory_rejects_missing_or_malformed_fields() {
        for meminfo in [
            "",
            "MemTotal: 200 kB",
            "MemTotal: 200 kB\nMemAvailable: NaN",
        ] {
            assert!(used_memory(meminfo.as_bytes()).is_err());
        }
    }
}
