#![cfg(target_os = "linux")]

use machine_info::Machine;

#[test]
fn collects_system_information_and_samples_without_delay() {
    let mut machine = Machine::new();
    let info = machine.system_info();
    assert!(info.memory > 0);
    assert!(info.total_processors > 0);

    let first = machine.system_status().unwrap();
    assert_eq!(first.cpu, 0);
    let next = machine.system_status().unwrap();
    assert!((0..=100).contains(&next.cpu));
    assert!(next.memory >= 0);
    assert!((next.memory as u64) * 1024 <= info.memory);

    let _ = machine.graphics_status();
}

#[test]
fn tracks_and_untracks_the_current_process() {
    let mut machine = Machine::new();
    let pid = std::process::id() as i32;
    assert!(machine.track_process(0).is_err());
    assert!(machine.track_process(-1).is_err());
    assert!(machine.track_process(i32::MAX).is_err());
    machine.track_process(pid).unwrap();

    let processes = machine.processes_status();
    assert_eq!(processes.len(), 1);
    assert_eq!(processes[0].pid, pid);
    assert!(processes[0].cpu.is_finite() && processes[0].cpu >= 0.0);

    machine.untrack_process(pid);
    assert!(machine.processes_status().is_empty());
}
