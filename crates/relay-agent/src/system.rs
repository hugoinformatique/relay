//! État de la machine, lu dans `/proc`.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use relay_protocol::system::{Capacity, HostInfo};

/// Charge du processeur, mesurée en continu : une lecture isolée ne dit rien.
#[derive(Debug, Clone, Default)]
pub struct Cpu(Arc<Mutex<Option<f32>>>);

impl Cpu {
    #[must_use]
    pub fn start() -> Self {
        let cpu = Self::default();
        let shared = cpu.clone();
        tokio::spawn(async move {
            let mut previous = read_cpu();
            loop {
                tokio::time::sleep(Duration::from_secs(3)).await;
                let current = read_cpu();
                let percent = previous.zip(current).and_then(|(old, new)| busy(old, new));
                *shared.0.lock().unwrap_or_else(PoisonError::into_inner) = percent;
                previous = current;
            }
        });
        cpu
    }

    #[must_use]
    pub fn percent(&self) -> Option<f32> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `(temps total, temps inactif)` depuis le démarrage.
fn read_cpu() -> Option<(u64, u64)> {
    parse_cpu(&std::fs::read_to_string("/proc/stat").ok()?)
}

fn parse_cpu(stat: &str) -> Option<(u64, u64)> {
    let line = stat.lines().find_map(|line| line.strip_prefix("cpu "))?;
    let times: Vec<u64> = line.split_whitespace().map_while(|time| time.parse().ok()).collect();
    // user nice system idle iowait irq softirq steal ; la suite est déjà comptée dans user.
    let total = times.iter().take(8).sum();
    Some((total, times.get(3)? + times.get(4)?))
}

fn busy((old_total, old_idle): (u64, u64), (total, idle): (u64, u64)) -> Option<f32> {
    let elapsed = total.checked_sub(old_total).filter(|elapsed| *elapsed > 0)?;
    let idle = idle.saturating_sub(old_idle).min(elapsed);
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    Some(((elapsed - idle) as f64 / elapsed as f64 * 100.0) as f32)
}

#[must_use]
pub fn memory() -> Option<Capacity> {
    parse_memory(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

fn parse_memory(meminfo: &str) -> Option<Capacity> {
    let field = |name: &str| {
        let line = meminfo.lines().find_map(|line| line.strip_prefix(name))?;
        line.split_whitespace().next()?.parse::<u64>().ok()?.checked_mul(1024)
    };
    Some(Capacity { total_bytes: field("MemTotal:")?, available_bytes: field("MemAvailable:")? })
}

/// Espace du disque qui porte `path`, tel que l'utilisateur peut s'en servir.
#[must_use]
pub fn disk(path: &std::path::Path) -> Option<Capacity> {
    let stats = rustix::fs::statvfs(path).ok()?;
    Some(Capacity {
        total_bytes: stats.f_blocks.checked_mul(stats.f_frsize)?,
        available_bytes: stats.f_bavail.checked_mul(stats.f_frsize)?,
    })
}

#[must_use]
pub fn load_average() -> Option<[f32; 3]> {
    let text = std::fs::read_to_string("/proc/loadavg").ok()?;
    let values: Vec<f32> = text.split(' ').take(3).filter_map(|value| value.parse().ok()).collect();
    values.try_into().ok()
}

#[must_use]
pub fn hostname() -> String {
    rustix::system::uname().nodename().to_string_lossy().into_owned()
}

#[must_use]
pub fn host() -> HostInfo {
    let name = rustix::system::uname();
    let text = |value: &std::ffi::CStr| value.to_string_lossy().into_owned();
    let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let os = release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .map_or_else(|| text(name.sysname()), |value| value.trim_matches('"').to_owned());
    let uptime = std::fs::read_to_string("/proc/uptime").ok();
    HostInfo {
        hostname: hostname(),
        os,
        kernel: text(name.release()),
        arch: text(name.machine()),
        cpus: std::thread::available_parallelism()
            .ok()
            .and_then(|count| u32::try_from(count.get()).ok())
            .unwrap_or(1),
        uptime_s: uptime.and_then(|text| text.split('.').next()?.parse().ok()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_share_between_two_readings() {
        let first = parse_cpu("cpu  100 0 100 700 100 0 0 0 50 0\ncpu0 1").unwrap();
        assert_eq!(first, (1000, 800));
        assert_eq!(busy(first, (1100, 875)), Some(25.0));
        assert_eq!(busy(first, first), None);
        assert_eq!(busy(first, (900, 700)), None);
    }

    #[test]
    fn memory_fields() {
        let memory = parse_memory("MemTotal:  16 kB\nMemFree: 1 kB\nMemAvailable:   4 kB\n");
        let memory = memory.unwrap();
        assert_eq!((memory.total_bytes, memory.available_bytes), (16384, 4096));
        assert!(parse_memory("MemTotal: 16 kB").is_none());
    }

    #[test]
    fn this_machine_is_readable() {
        assert!(memory().unwrap().total_bytes > 0);
        assert!(disk(std::path::Path::new("/")).unwrap().total_bytes > 0);
        assert!(load_average().is_some());
        assert!(!host().hostname.is_empty());
    }
}
