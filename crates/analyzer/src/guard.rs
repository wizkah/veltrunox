//! Runs the work in a second process and kills it before it can take the machine down: the
//! models can need more memory than there is, and the system then swaps until it stops
//! responding.

use crate::{AnalyzerError, runtime_path};
use std::{
    env, io,
    process::{Child, Command, ExitCode, Stdio},
    thread,
    time::Duration,
};
use sysinfo::{Disks, Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// Set for the process that does the work.
const GUARDED: &str = "VELTRUNOX_GUARDED";
/// Overrides the limit of the work's memory, in GiB.
const LIMIT_VARIABLE: &str = "VELTRUNOX_ANALYSIS_MEMORY_GB";
const GIB: u64 = 1 << 30;
const LEAST_FREE_DISK: u64 = GIB * 3 / 2;
const POLL: Duration = Duration::from_millis(200);
/// With `CUDA`, Windows commits far more than the work ever holds (7.5 GiB were seen).
const COMMITTED_WITH_A_CARD: u64 = GIB * 9;
/// Exit code of work that was killed here (`EX_TEMPFAIL`).
const STOPPED: u8 = 75;

pub fn is_the_work() -> bool {
    env::var_os(GUARDED).is_some()
}

#[derive(Debug, Clone, Copy)]
struct Limits {
    work: u64,
    physical: u64,
}

#[derive(Debug, Clone, Copy)]
struct Observed {
    work: u64,
    available: u64,
    /// `None` if it cannot be told.
    free_disk: Option<u64>,
}

/// Three quarters of the physical memory unless another limit is set in GiB.
fn limits(physical: u64, set: Option<&str>) -> Limits {
    let set = set
        .and_then(|text| text.parse::<f64>().ok())
        .filter(|gib| *gib > 0.0);
    Limits {
        work: set.map_or(physical / 4 * 3, |gib| (gib * GIB as f64) as u64),
        physical,
    }
}

/// Whether the work may try the graphics card without being stopped for that alone. A
/// card is no use if the watcher then ends the work instead of it going on.
fn room_for_a_card(limits: Limits, counts_commit: bool) -> bool {
    !counts_commit || limits.work >= COMMITTED_WITH_A_CARD
}

fn reason_to_stop(limits: Limits, observed: Observed) -> Option<String> {
    if observed.work > limits.work {
        let limit = limits.work as f64 / GIB as f64;
        return Some(format!("it needs more than {limit:.1} GB of memory"));
    }
    if observed.available < limits.physical / 20 {
        return Some("the system is running out of memory".to_owned());
    }
    if observed
        .free_disk
        .is_some_and(|free| free < LEAST_FREE_DISK)
    {
        return Some("the system disk is nearly full".to_owned());
    }
    None
}

/// Free space of the disk that holds the home directory, and with it the swap files.
fn free_system_disk() -> Option<u64> {
    let home = env::home_dir()?;
    Disks::new_with_refreshed_list()
        .ok()?
        .iter()
        .filter(|disk| home.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map(|disk| disk.available_space())
}

/// What the work holds: committed memory on Windows, resident elsewhere.
fn memory_of(system: &mut System, process: Pid) -> u64 {
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[process]),
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );
    system.process(process).map_or(0, |found| {
        if cfg!(windows) {
            found.virtual_memory()
        } else {
            found.memory()
        }
    })
}

/// The limits of this machine.
fn limits_here(system: &mut System) -> Limits {
    system.refresh_memory();
    limits(
        system.total_memory(),
        env::var(LIMIT_VARIABLE).ok().as_deref(),
    )
}

/// What this machine holds; without it the work cannot be watched.
fn this_system() -> io::Result<System> {
    System::new().map_err(io::Error::other)
}

fn watch(child: &mut Child, mut system: System) -> Result<ExitCode, AnalyzerError> {
    let limits = limits_here(&mut system);
    let process = Pid::from_u32(child.id());
    loop {
        if let Some(status) = child.try_wait()? {
            let code = status.code().and_then(|code| u8::try_from(code).ok());
            return Ok(ExitCode::from(code.unwrap_or(1)));
        }
        system.refresh_memory();
        let observed = Observed {
            work: memory_of(&mut system, process),
            available: system.available_memory(),
            free_disk: free_system_disk(),
        };
        if let Some(reason) = reason_to_stop(limits, observed) {
            child.kill()?;
            child.wait()?;
            eprintln!("analysis stopped: {reason}");
            return Ok(ExitCode::from(STOPPED));
        }
        thread::sleep(POLL);
    }
}

/// Runs this program again, with the same arguments, as a process that is watched. The
/// work reads its end of the input: it ends if this process does.
pub fn run(graphics: bool) -> Result<ExitCode, AnalyzerError> {
    let program = env::current_exe()?;
    let mut command = Command::new(&program);
    command
        .args(env::args_os().skip(1))
        .env(GUARDED, "1")
        .stdin(Stdio::piped());
    // The system reads where to look for libraries when a process starts.
    let mut system = this_system()?;
    let graphics = graphics && room_for_a_card(limits_here(&mut system), cfg!(windows));
    runtime_path::add_delivered(&mut command, &program, graphics);
    let mut child = command.spawn()?;
    watch(&mut child, system)
}

/// In the work: ends the process once the watching one is gone, so that no work goes on
/// unwatched.
pub fn end_with_the_watcher() {
    thread::spawn(|| {
        let mut rest = Vec::new();
        // Nothing is ever written; the end of the input is the end of the watcher.
        let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut rest);
        std::process::exit(i32::from(STOPPED));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const FINE: Observed = Observed {
        work: GIB,
        available: 4 * GIB,
        free_disk: Some(10 * GIB),
    };

    #[test]
    fn the_limit_is_three_quarters_of_the_memory_unless_set() {
        assert_eq!(limits(8 * GIB, None).work, 6 * GIB);
        assert_eq!(limits(8 * GIB, Some("2.5")).work, 5 * GIB / 2);
        assert_eq!(limits(8 * GIB, Some("none")).work, 6 * GIB);
    }

    #[test]
    fn the_card_is_left_alone_where_what_it_commits_would_stop_the_work() {
        let small = limits(8 * GIB, None);
        let large = limits(16 * GIB, None);
        assert!(!room_for_a_card(small, true));
        assert!(room_for_a_card(large, true));
        // Where the memory held counts, not what is committed.
        assert!(room_for_a_card(small, false));
    }

    #[test]
    fn work_is_stopped_for_its_memory_the_systems_memory_and_a_full_disk() {
        let limits = limits(16 * GIB, None);
        assert_eq!(reason_to_stop(limits, FINE), None);
        let hungry = Observed {
            work: 13 * GIB,
            ..FINE
        };
        let starved = Observed {
            available: GIB / 2,
            ..FINE
        };
        let full = Observed {
            free_disk: Some(GIB),
            ..FINE
        };
        for observed in [hungry, starved, full] {
            assert!(reason_to_stop(limits, observed).is_some(), "{observed:?}");
        }
    }
}
