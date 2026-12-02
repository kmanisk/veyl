//! Lazy provider-health cooldowns. No worker, timer, or durable retry state.
use std::{
    io,
    os::unix::fs::MetadataExt,
    path::Path,
    sync::Mutex,
    time::{Duration, Instant},
};

use super::MAX_SERVERS;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct Generation {
    dev: u64,
    ino: u64,
    changed: i64,
    changed_nsec: i64,
}

impl Generation {
    pub(super) fn read(path: &Path) -> io::Result<Self> {
        let meta = path.metadata()?;
        Ok(Self {
            dev: meta.dev(),
            ino: meta.ino(),
            changed: meta.ctime(),
            changed_nsec: meta.ctime_nsec(),
        })
    }
}

struct Failure {
    generation: Generation,
    id: String,
    count: u8,
    until: Instant,
}

#[derive(Default)]
struct Health {
    entries: Vec<Failure>,
}

impl Health {
    fn check(&mut self, generation: Generation, id: &str, now: Instant) -> io::Result<()> {
        self.entries.retain(|entry| entry.generation == generation);
        if self
            .entries
            .iter()
            .any(|entry| entry.id == id && entry.until > now)
        {
            return Err(io::Error::new(io::ErrorKind::WouldBlock, Cooldown));
        }
        Ok(())
    }

    fn observe(
        &mut self,
        generation: Generation,
        id: &str,
        now: Instant,
        result: Result<(), &io::Error>,
    ) {
        let position = self
            .entries
            .iter()
            .position(|entry| entry.generation == generation && entry.id == id);
        match result {
            Ok(()) => {
                if let Some(index) = position {
                    self.entries.swap_remove(index);
                }
            }
            Err(error) if transient(error) => {
                // Saturating count: 1, 2, 4, 8, 16, 30 seconds.
                if let Some(entry) = position.and_then(|index| self.entries.get_mut(index)) {
                    entry.count = entry.count.saturating_add(1).min(6);
                    entry.until = now + delay(entry.count);
                } else if self.entries.len() < MAX_SERVERS {
                    self.entries.push(Failure {
                        generation,
                        id: id.to_owned(),
                        count: 1,
                        until: now + delay(1),
                    });
                }
            }
            Err(_) => {}
        }
    }
}

fn delay(count: u8) -> Duration {
    Duration::from_secs(match count {
        0 | 1 => 1,
        2 => 2,
        3 => 4,
        4 => 8,
        5 => 16,
        _ => 30,
    })
}

#[derive(Debug)]
struct Cooldown;

impl std::fmt::Display for Cooldown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Upstream cooldown active")
    }
}

impl std::error::Error for Cooldown {}

pub(super) fn is_cooldown(error: &io::Error) -> bool {
    error.get_ref().is_some_and(|cause| cause.is::<Cooldown>())
}

#[derive(Debug)]
struct StartupTimeout;

impl std::fmt::Display for StartupTimeout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Upstream startup deadline exceeded")
    }
}

impl std::error::Error for StartupTimeout {}

pub(super) fn startup(error: io::Error) -> io::Error {
    if error.kind() == io::ErrorKind::TimedOut {
        io::Error::new(io::ErrorKind::TimedOut, StartupTimeout)
    } else {
        error
    }
}

fn transient(error: &io::Error) -> bool {
    // An admitted tool-call deadline does not indicate a provider crash.
    error
        .get_ref()
        .is_some_and(|cause| cause.is::<StartupTimeout>())
        || matches!(
            error.kind(),
            io::ErrorKind::UnexpectedEof
                | io::ErrorKind::BrokenPipe
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::ConnectionAborted
                | io::ErrorKind::ConnectionRefused
                | io::ErrorKind::NotConnected
        )
}

static HEALTH: Mutex<Health> = Mutex::new(Health {
    entries: Vec::new(),
});

pub(super) fn check(generation: Generation, id: &str) -> io::Result<()> {
    HEALTH
        .lock()
        .map_err(|_| io::Error::other("Upstream health state unavailable"))?
        .check(generation, id, Instant::now())
}

pub(super) fn observe<T>(
    generation: Generation,
    id: &str,
    result: &io::Result<T>,
) -> io::Result<()> {
    // Borrow the original error only during classification; retain no payload.
    let status = result.as_ref().map(|_| ());
    HEALTH
        .lock()
        .map_err(|_| io::Error::other("Upstream health state unavailable"))?
        .observe(generation, id, Instant::now(), status);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooldown_is_bounded_generation_scoped_and_reset_by_success() {
        let mut health = Health::default();
        let g = Generation {
            dev: 1,
            ino: 1,
            changed: 1,
            changed_nsec: 0,
        };
        let next = Generation { ino: 2, ..g };
        let mut now = Instant::now();
        let crash = io::Error::from(io::ErrorKind::UnexpectedEof);
        for seconds in [1, 2, 4, 8, 16, 30, 30] {
            assert!(health.check(g, "one", now).is_ok());
            health.observe(g, "one", now, Err(&crash));
            assert!(health.check(g, "one", now).is_err());
            assert!(health.check(g, "two", now).is_ok());
            assert!(
                health
                    .check(g, "one", now + Duration::from_millis(seconds * 1000 - 1))
                    .is_err()
            );
            now += Duration::from_secs(seconds);
            assert!(health.check(g, "one", now).is_ok());
        }
        health.observe(g, "one", now, Ok(()));
        health.observe(g, "one", now, Err(&crash));
        assert!(health.check(g, "one", now + Duration::from_secs(1)).is_ok());
        assert!(health.check(next, "one", now).is_ok());
        assert!(health.entries.is_empty());
        for i in 0..MAX_SERVERS + 1 {
            health.observe(next, &i.to_string(), now, Err(&crash));
        }
        assert_eq!(health.entries.len(), MAX_SERVERS);
    }

    #[test]
    fn cancellation_and_protocol_denial_do_not_create_health_failures() {
        let mut health = Health::default();
        let g = Generation {
            dev: 1,
            ino: 1,
            changed: 1,
            changed_nsec: 0,
        };
        for kind in [
            io::ErrorKind::Interrupted,
            io::ErrorKind::PermissionDenied,
            io::ErrorKind::InvalidData,
            io::ErrorKind::Other,
            io::ErrorKind::TimedOut,
        ] {
            health.observe(g, "one", Instant::now(), Err(&io::Error::from(kind)));
        }
        assert!(health.entries.is_empty());
        let now = Instant::now();
        let timeout = startup(io::ErrorKind::TimedOut.into());
        health.observe(g, "one", now, Err(&timeout));
        let error = health.check(g, "one", now).unwrap_err();
        assert!(is_cooldown(&error));
        assert!(!is_cooldown(&io::ErrorKind::WouldBlock.into()));
    }
}
