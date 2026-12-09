//! Shared session identity and lifetime; admission is adapter-owned.
use std::time::{Duration, Instant};

pub const IDLE_TIMEOUT: Duration = Duration::from_secs(1800);

pub struct OwnedSession<O, S, P> {
    owner: O,
    scope: S,
    last_used: Instant,
    pub protocol: P,
}

#[cfg(feature = "test-hooks")]
fn effective_idle_timeout() -> Duration {
    std::env::var_os("VEYL_TEST_TIME_CONTROL")
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|raw| {
            raw.lines()
                .find_map(|line| line.strip_prefix("session_idle_secs="))
                .and_then(|value| value.trim().parse::<u64>().ok())
        })
        .map(Duration::from_secs)
        .unwrap_or(IDLE_TIMEOUT)
}

#[cfg(not(feature = "test-hooks"))]
const fn effective_idle_timeout() -> Duration {
    IDLE_TIMEOUT
}

impl<O: PartialEq, S: PartialEq, P> OwnedSession<O, S, P> {
    pub fn new(owner: O, scope: S, protocol: P) -> Self {
        Self {
            owner,
            scope,
            last_used: Instant::now(),
            protocol,
        }
    }
    pub fn belongs_to(&self, owner: &O, scope: &S) -> bool {
        &self.owner == owner && &self.scope == scope
    }
    pub fn owner(&self) -> &O {
        &self.owner
    }
    pub fn scope(&self) -> &S {
        &self.scope
    }
    pub fn is_live(&self) -> bool {
        self.last_used.elapsed() < effective_idle_timeout()
    }
    pub fn idle_remaining(&self) -> Duration {
        effective_idle_timeout().saturating_sub(self.last_used.elapsed())
    }
    pub fn touch(&mut self) {
        self.last_used = Instant::now();
    }
}

pub fn random_id<const N: usize>() -> Result<String, getrandom::Error> {
    use std::fmt::Write;
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes)?;
    let mut id = String::with_capacity(N * 2);
    for byte in bytes {
        let _ = write!(id, "{byte:02x}");
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owner_scope_and_expiry() {
        let mut session = OwnedSession::new("alice", false, 42);
        assert!(session.belongs_to(&"alice", &false));
        assert!(!session.belongs_to(&"bob", &false));
        assert!(!session.belongs_to(&"alice", &true));
        assert!(session.is_live());
        session.last_used = Instant::now() - IDLE_TIMEOUT;
        assert!(!session.is_live());
        assert!(session.idle_remaining().is_zero());
        session.touch();
        assert!(session.is_live());
        assert_eq!(session.protocol, 42);
    }
    #[test]
    fn wire_lengths() {
        let a = random_id::<24>().unwrap();
        let b = random_id::<32>().unwrap();
        assert_eq!(a.len(), 48);
        assert_eq!(b.len(), 64);
        assert!(
            a.bytes()
                .chain(b.bytes())
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
    }
}
