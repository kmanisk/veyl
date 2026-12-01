//! Verification boundary for independently observed provider requests.
//! The operator must provision a trusted bridge, not a model-controlled signer.
//! Transport admission must bind the live authenticated session and serialize
//! verification, durable pre-turn capture, and mutation. No request-ID fallback.
use sha2::{Digest, Sha256};
use tokio_rustls::rustls::{SignatureScheme, crypto::ring};

const DOMAIN: &[u8; 24] = b"VEYL-PROVIDER-TURN-V1\0\0\0";
pub const CLAIM_BYTES: usize = DOMAIN.len() + 6 * 32 + 24 + 4 * 8;
pub const MAX_VALIDITY_SECONDS: u64 = 30;
pub type Id = [u8; 32];

/// Derived exclusively from the server's authenticated context. Authorization
/// binds credential/grant family, approved workspace and endpoint generation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub client: Id,
    pub session: [u8; 24],
    pub authorization: Id,
}

/// Fixed-width wire format avoids ambiguous JSON and unbounded parsing.
#[derive(Clone, Copy)]
pub struct Claims {
    pub binding: Binding,
    pub provider: Id,
    pub conversation: Id,
    pub turn: Id,
    pub request_sha256: Id,
    pub turn_number: u64,
    pub request_number: u64,
    pub issued_at: u64,
    pub expires_at: u64,
}
impl Claims {
    pub fn encode(&self) -> [u8; CLAIM_BYTES] {
        let mut out = [0; CLAIM_BYTES];
        let mut offset = 0;
        for bytes in [
            DOMAIN.as_slice(),
            self.binding.client.as_slice(),
            self.binding.session.as_slice(),
            self.binding.authorization.as_slice(),
            self.provider.as_slice(),
            self.conversation.as_slice(),
            self.turn.as_slice(),
            self.request_sha256.as_slice(),
            &self.turn_number.to_be_bytes(),
            &self.request_number.to_be_bytes(),
            &self.issued_at.to_be_bytes(),
            &self.expires_at.to_be_bytes(),
        ] {
            out[offset..offset + bytes.len()].copy_from_slice(bytes);
            offset += bytes.len();
        }
        out
    }

    pub fn decode(wire: &[u8]) -> Result<Self, Error> {
        let wire: &[u8; CLAIM_BYTES] = wire.try_into().map_err(|_| Error::Malformed)?;
        if &wire[..DOMAIN.len()] != DOMAIN {
            return Err(Error::Malformed);
        }
        let mut offset = DOMAIN.len();
        fn take<const N: usize>(wire: &[u8], offset: &mut usize) -> Result<[u8; N], Error> {
            let end = offset.checked_add(N).ok_or(Error::Malformed)?;
            let value = wire
                .get(*offset..end)
                .ok_or(Error::Malformed)?
                .try_into()
                .map_err(|_| Error::Malformed)?;
            *offset = end;
            Ok(value)
        }
        Ok(Self {
            binding: Binding {
                client: take(wire, &mut offset)?,
                session: take(wire, &mut offset)?,
                authorization: take(wire, &mut offset)?,
            },
            provider: take(wire, &mut offset)?,
            conversation: take(wire, &mut offset)?,
            turn: take(wire, &mut offset)?,
            request_sha256: take(wire, &mut offset)?,
            turn_number: u64::from_be_bytes(take(wire, &mut offset)?),
            request_number: u64::from_be_bytes(take(wire, &mut offset)?),
            issued_at: u64::from_be_bytes(take(wire, &mut offset)?),
            expires_at: u64::from_be_bytes(take(wire, &mut offset)?),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Malformed,
    Signature,
    Binding,
    Provider,
    Request,
    Expired,
    Replay,
    Turn,
}

/// The key and provider ID must come from local operator trust configuration.
#[derive(Clone)]
pub struct TrustedProvider {
    provider: Id,
    public_key: Id,
}
impl TrustedProvider {
    pub fn provider(&self) -> Id {
        self.provider
    }

    pub fn new(provider: Id, public_key: Id) -> Self {
        Self {
            provider,
            public_key,
        }
    }

    pub fn verify(
        &self,
        binding: &Binding,
        body_hash: &Id,
        wire: &[u8],
        signature: &[u8],
        now: u64,
    ) -> Result<VerifiedTurn, Error> {
        let c = Claims::decode(wire)?;
        if signature.len() != 64 {
            return Err(Error::Malformed);
        }
        if c.binding != *binding {
            return Err(Error::Binding);
        }
        if c.provider != self.provider {
            return Err(Error::Provider);
        }
        if c.request_sha256 != *body_hash {
            return Err(Error::Request);
        }
        if c.issued_at > now
            || now >= c.expires_at
            || c.expires_at
                .checked_sub(c.issued_at)
                .is_none_or(|n| n == 0 || n > MAX_VALIDITY_SECONDS)
        {
            return Err(Error::Expired);
        }
        if c.conversation == [0; 32]
            || c.turn == [0; 32]
            || c.turn_number == 0
            || c.request_number == 0
        {
            return Err(Error::Malformed);
        }
        // Existing pinned rustls/ring Ed25519. No algorithm selection by caller.
        let algorithms = ring::default_provider().signature_verification_algorithms;
        if !algorithms
            .mapping
            .iter()
            .find(|(scheme, _)| *scheme == SignatureScheme::ED25519)
            .is_some_and(|(_, candidates)| {
                candidates.iter().any(|a| {
                    a.verify_signature(&self.public_key, wire, signature)
                        .is_ok()
                })
            })
        {
            return Err(Error::Signature);
        }
        Ok(VerifiedTurn {
            claims: c,
            key_id: Sha256::digest(self.public_key).into(),
        })
    }
}

/// Cannot be constructed from unverified caller metadata.
pub struct VerifiedTurn {
    claims: Claims,
    key_id: Id,
}
impl VerifiedTurn {
    pub fn claims(&self) -> &Claims {
        &self.claims
    }
    pub fn key_id(&self) -> Id {
        self.key_id
    }
    /// Namespace for checkpoint/undo/receipt records. Resume must explicitly
    /// rebind the transport session; a reconnect is not implicit authority.
    pub fn owner_digest(&self) -> Id {
        let c = &self.claims;
        let mut hash = Sha256::new();
        hash.update(b"VEYL-PROVIDER-OWNER-V1\0");
        hash.update(c.binding.client);
        hash.update(c.binding.session);
        hash.update(c.binding.authorization);
        hash.update(c.provider);
        hash.update(c.conversation);
        hash.update(self.key_id);
        hash.finalize().into()
    }
    pub fn turn_digest(&self) -> Id {
        self.turn_digest_for(self.owner_digest())
    }
    pub fn turn_digest_for(&self, owner: Id) -> Id {
        let mut hash = Sha256::new();
        hash.update(b"VEYL-PROVIDER-CAPTURE-V1\0");
        hash.update(owner);
        hash.update(self.claims.turn);
        hash.update(self.claims.turn_number.to_be_bytes());
        hash.finalize().into()
    }
}

/// Bounded cursor per live server-owned session. The transport must retain an
/// execution guard until the admitted operation finishes. A fresh transport
/// session receives a fresh binding, so old signed requests cannot replay.
pub struct Fence {
    binding: Binding,
    active: Option<VerifiedTurn>,
}
impl Fence {
    pub fn matches_binding(&self, binding: &Binding) -> bool {
        self.binding == *binding
    }

    pub fn new(binding: Binding) -> Self {
        Self {
            binding,
            active: None,
        }
    }
    pub fn admit(
        &mut self,
        provider: &TrustedProvider,
        body_hash: &Id,
        wire: &[u8],
        signature: &[u8],
        now: u64,
    ) -> Result<&VerifiedTurn, Error> {
        let next = provider.verify(&self.binding, body_hash, wire, signature, now)?;
        let c = &next.claims;
        if let Some(previous) = &self.active {
            let old = &previous.claims;
            if previous.key_id != next.key_id
                || old.provider != c.provider
                || old.conversation != c.conversation
            {
                return Err(Error::Provider);
            }
            if old.request_number.checked_add(1) != Some(c.request_number) {
                return Err(Error::Replay);
            }
            if c.turn_number == old.turn_number {
                if c.turn != old.turn {
                    return Err(Error::Turn);
                }
            } else if old.turn_number.checked_add(1) != Some(c.turn_number) || c.turn == old.turn {
                return Err(Error::Turn);
            }
        } else if c.turn_number != 1 || c.request_number != 1 {
            return Err(Error::Replay);
        }
        Ok(self.active.insert(next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_rustls::rustls::pki_types::PrivatePkcs8KeyDer;
    // RFC 8032 test vector 1. Public test material; no runtime signing path.
    const SEED: [u8; 32] = [
        0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c,
        0xc4, 0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae,
        0x7f, 0x60,
    ];
    const PUBLIC: Id = [
        0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07,
        0x3a, 0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07,
        0x51, 0x1a,
    ];
    fn sign(wire: &[u8]) -> Vec<u8> {
        let mut der = vec![
            0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22,
            0x04, 0x20,
        ];
        der.extend_from_slice(&SEED);
        ring::sign::any_eddsa_type(&PrivatePkcs8KeyDer::from(der))
            .unwrap()
            .choose_scheme(&[SignatureScheme::ED25519])
            .unwrap()
            .sign(wire)
            .unwrap()
    }
    fn claims() -> Claims {
        Claims {
            binding: Binding {
                client: [1; 32],
                session: [2; 24],
                authorization: [3; 32],
            },
            provider: [4; 32],
            conversation: [5; 32],
            turn: [6; 32],
            request_sha256: Sha256::digest(b"exact body").into(),
            turn_number: 1,
            request_number: 1,
            issued_at: 100,
            expires_at: 130,
        }
    }
    fn provider() -> TrustedProvider {
        TrustedProvider::new([4; 32], PUBLIC)
    }
    fn admit<'a>(
        f: &'a mut Fence,
        p: &TrustedProvider,
        c: &Claims,
        now: u64,
    ) -> Result<&'a VerifiedTurn, Error> {
        let wire = c.encode();
        f.admit(p, &c.request_sha256, &wire, &sign(&wire), now)
    }
    #[test]
    fn exact_proof_and_stable_turn_digests() {
        let mut c = claims();
        let p = provider();
        let mut f = Fence::new(c.binding);
        let v = admit(&mut f, &p, &c, 100).unwrap();
        let (owner, turn) = (v.owner_digest(), v.turn_digest());
        c.request_number = 2;
        c.request_sha256 = Sha256::digest(b"next body").into();
        let v = admit(&mut f, &p, &c, 101).unwrap();
        assert_eq!(owner, v.owner_digest());
        assert_eq!(turn, v.turn_digest());
        c.request_number = 3;
        c.turn_number = 2;
        c.turn = [7; 32];
        let v = admit(&mut f, &p, &c, 102).unwrap();
        assert_eq!(owner, v.owner_digest());
        assert_ne!(turn, v.turn_digest());
    }
    #[test]
    fn rejects_forgery_and_body_substitution() {
        let c = claims();
        let p = provider();
        let mut f = Fence::new(c.binding);
        let wire = c.encode();
        let mut sig = sign(&wire);
        sig[0] ^= 1;
        assert_eq!(
            f.admit(&p, &c.request_sha256, &wire, &sig, 100).err(),
            Some(Error::Signature)
        );
        let sig = sign(&wire);
        assert_eq!(
            f.admit(&p, &[0; 32], &wire, &sig, 100).err(),
            Some(Error::Request)
        );
        let other = Claims { turn: [9; 32], ..c };
        assert_eq!(
            f.admit(&p, &c.request_sha256, &other.encode(), &sig, 100)
                .err(),
            Some(Error::Signature)
        );
        assert!(admit(&mut f, &p, &c, 100).is_ok());
    }
    #[test]
    fn rejects_cross_client_session_authorization_and_provider() {
        let c = claims();
        let p = provider();
        for b in [
            Binding {
                client: [9; 32],
                ..c.binding
            },
            Binding {
                session: [9; 24],
                ..c.binding
            },
            Binding {
                authorization: [9; 32],
                ..c.binding
            },
        ] {
            assert_eq!(
                admit(&mut Fence::new(b), &p, &c, 100).err(),
                Some(Error::Binding)
            );
        }
        let mut f = Fence::new(c.binding);
        assert_eq!(
            admit(&mut f, &TrustedProvider::new([9; 32], PUBLIC), &c, 100).err(),
            Some(Error::Provider)
        );
        assert_eq!(
            admit(&mut f, &TrustedProvider::new([4; 32], [9; 32]), &c, 100).err(),
            Some(Error::Signature)
        );
        assert!(admit(&mut f, &p, &c, 100).is_ok());
        assert_eq!(
            admit(
                &mut f,
                &p,
                &Claims {
                    conversation: [9; 32],
                    request_number: 2,
                    ..c
                },
                101
            )
            .err(),
            Some(Error::Provider)
        );
    }
    #[test]
    fn rejects_replay_and_turn_rebinding() {
        let c = claims();
        let p = provider();
        let mut f = Fence::new(c.binding);
        assert!(admit(&mut f, &p, &c, 100).is_ok());
        assert_eq!(admit(&mut f, &p, &c, 100).err(), Some(Error::Replay));
        for changed in [
            Claims {
                request_number: 2,
                turn: [9; 32],
                ..c
            },
            Claims {
                request_number: 2,
                turn_number: 3,
                turn: [9; 32],
                ..c
            },
            Claims {
                request_number: 2,
                turn_number: 2,
                ..c
            },
        ] {
            assert_eq!(admit(&mut f, &p, &changed, 101).err(), Some(Error::Turn));
        }
        assert_eq!(
            admit(
                &mut f,
                &p,
                &Claims {
                    request_number: 3,
                    ..c
                },
                101
            )
            .err(),
            Some(Error::Replay)
        );
        assert!(
            admit(
                &mut f,
                &p,
                &Claims {
                    request_number: 2,
                    turn_number: 2,
                    turn: [7; 32],
                    ..c
                },
                101
            )
            .is_ok()
        );
        assert_eq!(
            admit(
                &mut f,
                &p,
                &Claims {
                    request_number: 3,
                    ..c
                },
                102
            )
            .err(),
            Some(Error::Turn)
        );
    }
    #[test]
    fn rejects_expired_future_unbounded_and_malformed_proofs() {
        let c = claims();
        let p = provider();
        let mut f = Fence::new(c.binding);
        assert_eq!(admit(&mut f, &p, &c, 99).err(), Some(Error::Expired));
        assert_eq!(admit(&mut f, &p, &c, 130).err(), Some(Error::Expired));
        assert_eq!(
            admit(
                &mut f,
                &p,
                &Claims {
                    expires_at: 131,
                    ..c
                },
                100
            )
            .err(),
            Some(Error::Expired)
        );
        let wire = c.encode();
        let sig = sign(&wire);
        assert_eq!(
            f.admit(&p, &c.request_sha256, &wire[..wire.len() - 1], &sig, 100)
                .err(),
            Some(Error::Malformed)
        );
        assert_eq!(
            f.admit(&p, &c.request_sha256, &wire, &sig[..63], 100).err(),
            Some(Error::Malformed)
        );
        assert_eq!(
            admit(
                &mut f,
                &p,
                &Claims {
                    request_number: 0,
                    ..c
                },
                100
            )
            .err(),
            Some(Error::Malformed)
        );
        assert!(admit(&mut f, &p, &c, 100).is_ok());
    }
}
