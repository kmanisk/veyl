//! Active grant snapshots only. Pending consent and unredeemed codes never
//! survive restart. All bearer material is represented by SHA-256 digests.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Family {
    client: String,
    redirect: String,
    resource: String,
    local_client: String,
    #[serde(default)]
    mode: ConnectionMode,
    #[serde(default, skip_serializing_if = "YoloOptionalScope::is_empty")]
    optional_scopes: YoloOptionalScope,
    challenge: String,
    code: String,
    access: String,
    refresh: String,
    spent: Vec<String>,
    access_until_ms: u64,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    family_until_ms: Option<u64>,
}

impl Family {
    pub(crate) fn active_code(&self, local_client: &str, now_ms: u64) -> Option<Digest32> {
        (self.local_client == local_client
            && self.access_until_ms > now_ms
            && self.is_unexpired(now_ms))
            .then(|| decode(&self.code).ok())
            .flatten()
    }

    pub(crate) fn matches_active(
        &self,
        oauth_client: &str,
        local_client: &str,
        expected_code: &Digest32,
        now_ms: u64,
    ) -> bool {
        self.client == oauth_client
            && self.active_code(local_client, now_ms).is_some_and(|code| same(&code, expected_code))
    }

    pub(crate) fn matches_mode(&self, required_yolo: bool) -> bool {
        !required_yolo || self.mode == ConnectionMode::Yolo
    }

    pub(crate) fn client(&self) -> &str {
        &self.client
    }

    pub(crate) fn mode(&self) -> ConnectionMode {
        self.mode
    }

    pub(crate) fn is_persistent(&self) -> bool {
        self.family_until_ms.is_none()
    }

    pub(crate) fn is_unexpired(&self, now_ms: u64) -> bool {
        self.family_until_ms.is_none_or(|until| until > now_ms)
    }
}

fn encode(digest: &Digest32) -> String {
    URL_SAFE_NO_PAD.encode(digest)
}
fn decode(value: &str) -> Result<Digest32, Error> {
    challenge_digest(value).ok_or(Error::InvalidRequest)
}
fn deadline(until: Instant, now: Instant, epoch_ms: u64) -> Result<u64, Error> {
    epoch_ms
        .checked_add(
            u64::try_from(until.saturating_duration_since(now).as_millis())
                .map_err(|_| Error::Unavailable)?,
        )
        .ok_or(Error::Unavailable)
}

impl GrantStore {
    pub(crate) fn snapshot(&self, now: Instant, epoch_ms: u64) -> Result<Vec<Family>, Error> {
        self.entries
            .iter()
            .filter_map(|entry| {
                let Stage::Active {
                    code,
                    local_client,
                    mode,
                    optional_scopes,
                    access,
                    refresh,
                    spent_refresh,
                    access_until,
                    family_until,
                } = &entry.stage
                else {
                    return None;
                };
                if family_until.is_some_and(|until| until <= now) {
                    return None;
                }
                Some((|| {
                    Ok(Family {
                        client: entry.request.binding.client_id.clone(),
                        redirect: entry.request.binding.redirect_uri.clone(),
                        resource: entry.request.binding.resource.clone(),
                        local_client: local_client.clone(),
                        mode: *mode,
                        optional_scopes: optional_scopes.clone(),
                        challenge: encode(&entry.request.challenge),
                        code: encode(code),
                        access: encode(access),
                        refresh: encode(refresh),
                        spent: spent_refresh.iter().map(encode).collect(),
                        access_until_ms: deadline(*access_until, now, epoch_ms)?,
                        family_until_ms: family_until
                            .map(|until| deadline(until, now, epoch_ms))
                            .transpose()?,
                    })
                })())
            })
            .collect()
    }

    pub(crate) fn restore(
        families: Vec<Family>,
        saved_ms: u64,
        epoch_ms: u64,
        now: Instant,
        local: &str,
        validate: impl Fn(&str, &str, &str) -> bool,
    ) -> Result<Self, Error> {
        if saved_ms > epoch_ms || families.len() > MAX_GRANTS {
            return Err(Error::InvalidRequest);
        }
        let mut store = Self::default();
        let mut digests = BTreeSet::new();
        for family in families {
            if family.local_client != local
                || !bounded(local, 128)
                || !validate(&family.client, &family.redirect, &family.resource)
                || family.spent.len() > MAX_ROTATIONS
                || family.family_until_ms.is_some_and(|until| {
                    until < saved_ms
                        || until - saved_ms > FAMILY_TTL.as_millis() as u64
                        || family.access_until_ms > until
                })
                || family.access_until_ms.saturating_sub(saved_ms) > ACCESS_TTL.as_millis() as u64
            {
                return Err(Error::InvalidRequest);
            }
            let code = decode(&family.code)?;
            let access = decode(&family.access)?;
            let refresh = decode(&family.refresh)?;
            let spent: Vec<_> = family
                .spent
                .iter()
                .map(|v| decode(v))
                .collect::<Result<_, _>>()?;
            let challenge = decode(&family.challenge)?;
            for digest in [code, access, refresh]
                .into_iter()
                .chain(spent.iter().copied())
            {
                if !digests.insert(digest) {
                    return Err(Error::InvalidRequest);
                }
            }
            let binding = Binding::new(&family.client, &family.redirect, &family.resource)?;
            if family.family_until_ms.is_some_and(|until| until <= epoch_ms) {
                continue;
            }
            let family_until = family.family_until_ms.map(|until| {
                now.checked_add(Duration::from_millis(until - epoch_ms))
                    .ok_or(Error::InvalidRequest)
            }).transpose()?;
            let access_until = now
                .checked_add(Duration::from_millis(
                    family.access_until_ms.saturating_sub(epoch_ms),
                ))
                .ok_or(Error::InvalidRequest)?;
            store.entries.push(Entry {
                request: AuthorizationRequest {
                    binding,
                    challenge,
                    state: None,
                },
                stage: Stage::Active {
                    code,
                    local_client: family.local_client,
                    mode: family.mode,
                    optional_scopes: family.optional_scopes,
                    access,
                    refresh,
                    spent_refresh: spent,
                    access_until,
                    family_until,
                },
            });
        }
        Ok(store)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const V: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    const C: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
    const R: &str = "https://node.example/mcp";
    const D: &str = "https://client.example/callback";
    fn binding() -> Binding {
        Binding::new("client", D, R).unwrap()
    }
    fn valid(c: &str, d: &str, r: &str) -> bool {
        c == "client" && d == D && r == R
    }
    fn issue(s: &mut GrantStore, t: Instant) -> (String, Tokens) {
        let h = s
            .begin(
                AuthorizationRequest::new(binding(), C, "S256", None).unwrap(),
                t,
            )
            .unwrap();
        let c = s.approve_local(&h, "local", t).unwrap().code;
        let tokens = s.exchange(&c, &binding(), V, t).unwrap();
        (c, tokens)
    }
    #[test]
    fn restart_preserves_replay_history_and_family_identity() {
        let t = Instant::now();
        let mut s = GrantStore::default();
        let (code, a) = issue(&mut s, t);
        let b = s.refresh(&a.refresh_token, "client", R, t).unwrap();
        let family = s.authenticate(&b.access_token, R, t).unwrap().family;
        let snapshot = s.snapshot(t, 1_000_000).unwrap();
        let raw = serde_json::to_string(&snapshot).unwrap();
        for secret in [
            &code,
            &a.access_token,
            &a.refresh_token,
            &b.access_token,
            &b.refresh_token,
            V,
        ] {
            assert!(!raw.contains(secret));
        }
        let mut resumed =
            GrantStore::restore(snapshot, 1_000_000, 1_001_000, t, "local", valid).unwrap();
        assert_eq!(
            resumed.authenticate(&b.access_token, R, t).unwrap().family,
            family
        );
        assert!(resumed.authenticate(&a.access_token, R, t).is_none());
        assert!(resumed.refresh(&a.refresh_token, "client", R, t).is_err());
        assert!(resumed.authenticate(&b.access_token, R, t).is_none());
        assert!(resumed.snapshot(t, 1_001_000).unwrap().is_empty());
    }
    #[test]
    fn persistent_connection_renews_after_long_gap_and_bounded_rotation_history() {
        let now = Instant::now();
        let mut store = GrantStore::default();
        let pending = store.begin(
            AuthorizationRequest::new(binding(), C, "S256", None).unwrap(), now,
        ).unwrap();
        let digest = token_digest(&pending).unwrap();
        assert!(store.pending_digest(&digest, now));
        assert!(!store.pending_digest(&digest, now + PENDING_TTL));
        let code = store.approve_local_connection(
            &pending, "local", ConnectionMode::Yolo, now, true,
        ).unwrap().code;
        assert!(!store.pending_digest(&digest, now));
        assert!(store.approve_local(&pending, "local", now).is_err());
        let issued = store.exchange(&code, &binding(), V, now).unwrap();
        let family = store.authenticate(&issued.access_token, R, now).unwrap().family;
        let original = issued.refresh_token.clone();
        let epoch = 1_000_000;
        let snapshot = store.snapshot(now, epoch).unwrap();
        let mut malformed = serde_json::to_value(&snapshot[0]).unwrap();
        malformed.as_object_mut().unwrap().remove("family_until_ms");
        assert!(serde_json::from_value::<Family>(malformed).is_err());
        assert!(snapshot[0].is_persistent());
        let after = epoch + (FAMILY_TTL.as_millis() as u64) * 90;
        let mut restored = GrantStore::restore(snapshot, epoch, after, now, "local", valid).unwrap();
        assert!(restored.authenticate(&issued.access_token, R, now).is_none());
        let mut tokens = issued;
        let mut recent = String::new();
        for _ in 0..=MAX_ROTATIONS {
            recent = tokens.refresh_token;
            tokens = restored.refresh(&recent, "client", R, now).unwrap();
        }
        let active = restored.authenticate(&tokens.access_token, R, now).unwrap();
        assert_eq!(active.family, family);
        assert_eq!(active.mode, ConnectionMode::Yolo);
        assert!(restored.refresh(&original, "client", R, now).is_err());
        assert!(restored.authenticate(&tokens.access_token, R, now).is_some());
        assert!(restored.refresh(&recent, "client", R, now).is_err());
        assert!(restored.authenticate(&tokens.access_token, R, now).is_none());
    }

    #[test]
    fn restore_checks_expiry_clock_binding_and_duplicate_digests() {
        let t = Instant::now();
        let mut s = GrantStore::default();
        let (code, a) = issue(&mut s, t);
        let snap = || s.snapshot(t, 1_000_000).unwrap();
        assert!(GrantStore::restore(snap(), 1_000_000, 999_999, t, "local", valid).is_err());
        assert!(GrantStore::restore(snap(), 1_000_000, 1_000_000, t, "other", valid).is_err());
        assert!(
            GrantStore::restore(snap(), 1_000_000, 1_000_000, t, "local", |_, _, _| false).is_err()
        );
        let mut malformed = snap();
        malformed[0].refresh = malformed[0].access.clone();
        assert!(GrantStore::restore(malformed, 1_000_000, 1_000_000, t, "local", valid).is_err());
        let mut malformed = snap();
        *malformed[0].family_until_ms.as_mut().unwrap() += 1;
        assert!(GrantStore::restore(malformed, 1_000_000, 1_000_000, t, "local", valid).is_err());
        let mut expired =
            GrantStore::restore(snap(), 1_000_000, 1_900_000, t, "local", valid).unwrap();
        assert!(expired.authenticate(&a.access_token, R, t).is_none());
        let b = expired.refresh(&a.refresh_token, "client", R, t).unwrap();
        assert!(expired.exchange(&code, &binding(), V, t).is_err());
        assert!(expired.authenticate(&b.access_token, R, t).is_none());
        let expired =
            GrantStore::restore(snap(), 1_000_000, 87_400_000, t, "local", valid).unwrap();
        assert!(expired.snapshot(t, 87_400_000).unwrap().is_empty());
    }
}
