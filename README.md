# Machine Info

Get information about your machine and monitor the resources usage.


[![Crates.io][crates-badge]][crates-url]
[![Apache 2 licensed][apache-badge]][apache-url]
[![CI][ci-badge]][ci-url]

[crates-badge]: https://img.shields.io/crates/v/machine-info.svg
[crates-url]: https://crates.io/crates/machine-info
[apache-badge]: https://img.shields.io/badge/license-apache2-blue.svg
[apache-url]: https://github.com/wixet-limited/machine-info-rs/blob/master/LICENSE
[ci-badge]: https://github.com/wixet-limited/machine-info-rs/actions/workflows/ci.yml/badge.svg?branch=master
[ci-url]: https://github.com/wixet-limited/machine-info-rs/actions/workflows/ci.yml

[Website](https://wixet.com) |
[API Docs](https://docs.rs/machine-info/latest/machine-info)

## Overview

Machine Info collects a hardware and operating system snapshot. On Linux it also
samples global CPU and memory usage and the CPU usage of explicitly tracked
processes. Resource sampling reads procfs.

Building this version requires Rust 1.95 or newer.

## Example

This example samples the current process and the system once per second.

```rust
use machine_info::Machine;
use std::{thread, time::Duration};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut machine = Machine::new();
    machine.track_process(std::process::id() as i32)?;
    machine.system_status()?;

    for _ in 0..10 {
        thread::sleep(Duration::from_secs(1));
        println!("{:?}", machine.system_status()?);
        println!("{:?}", machine.processes_status());
        println!("{:?}", machine.graphics_status());
    }

    Ok(())
}
```

The first call to `system_status()` establishes the CPU baseline and returns 0%
CPU usage. Memory usage is reported in KiB. Per-process CPU usage is relative
to one logical CPU and can exceed 100% for multithreaded processes.

## GPU support

`Machine::system_info().graphics` lists NVIDIA GPUs when NVML is available and AMD
PCI graphics devices on Linux via sysfs. AMD cards use their PCI address as the ID
and fall back to a name containing the PCI vendor and device IDs when the driver
doesn't provide a product name. Unavailable AMD VRAM and temperature readings
are reported as zero.

`Machine::graphics_status()` reports live GPU usage for NVIDIA GPUs through NVML.
Unavailable NVIDIA metrics are reported as zero.

## Features

Enable the `v4l` feature to list Video4Linux devices on Linux. It reads device
nodes and their names from sysfs without native build dependencies.

```toml
[dependencies]
machine-info = { version = "1", features = ["v4l"] }
```

## Releasing

Merge the version bump in `Cargo.toml` into `master`. Tag that commit with the
matching version and push the tag to GitHub. For example, for version `1.0.10`:

```sh
git switch master
git pull --ff-only
git tag -a v1.0.10 -m "Release v1.0.10"
git push origin v1.0.10
```

GitHub Actions checks that the tag matches `Cargo.toml` and points to a commit
on `master`. It publishes to crates.io after `Rust CI` passes.

Publishing uses [crates.io Trusted Publishing][trusted-publishing]. In the
[crate settings][crate-settings], the GitHub publisher must use owner
`wixet-limited`, repository `machine-info-rs`, workflow `ci.yml`, and
environment `crates-io`.

[trusted-publishing]: https://crates.io/docs/trusted-publishing
[crate-settings]: https://crates.io/crates/machine-info/settings

## Related Projects

This crate is based on other awesome libraries like:

* [`sysinfo`]: sysinfo is a crate used to get a system’s information.
* [`nvml-wrapper`]: A safe and ergonomic Rust wrapper for the NVIDIA Management Library (NVML)


[`sysinfo`]: https://github.com/GuillaumeGomez/sysinfo
[`nvml-wrapper`]: https://github.com/Cldfire/nvml-wrapper


## License

This project is licensed under the [Apache 2 license].

[Apache 2 license]: https://github.com/wixet-limited/machine-info-rs/blob/master/LICENSE
