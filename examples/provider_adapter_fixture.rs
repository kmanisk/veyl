//! Disposable Phase 3C reference adapter. Not linked into the gateway.
#![forbid(unsafe_code)]

#[cfg(not(target_os = "linux"))]
fn main() -> std::process::ExitCode {
    std::process::ExitCode::FAILURE
}

#[cfg(target_os = "linux")]
mod fixture {
    use mcp_gateway::core::provider_turn::{CLAIM_BYTES, Claims, MAX_VALIDITY_SECONDS};
    use sha2::{Digest, Sha256};
    use std::io::{self, Read, Write};
    use std::time::{SystemTime, UNIX_EPOCH};
    use tokio_rustls::rustls::{SignatureScheme, crypto::ring, pki_types::PrivatePkcs8KeyDer};

    const MAGIC: &[u8; 8] = b"VYADPT01";
    const SIGN: u8 = 1;
    const MAX_BODY: usize = 1_048_576;

    #[derive(Clone, Copy)]
    enum Refusal {
        Version = 1,
        Capability = 2,
        Malformed = 3,
        Size = 4,
        Claims = 5,
        Signing = 6,
    }

    fn read<const N: usize>(input: &mut impl Read) -> Result<[u8; N], Refusal> {
        let mut bytes = [0; N];
        input
            .read_exact(&mut bytes)
            .map_err(|_| Refusal::Malformed)?;
        Ok(bytes)
    }

    fn evidence(input: &mut impl Read) -> Result<([u8; CLAIM_BYTES], Vec<u8>), Refusal> {
        if &read::<8>(input)? != MAGIC {
            return Err(Refusal::Version);
        }
        if read::<1>(input)? != [SIGN] {
            return Err(Refusal::Capability);
        }
        let wire = read::<CLAIM_BYTES>(input)?;
        let len =
            usize::try_from(u32::from_be_bytes(read::<4>(input)?)).map_err(|_| Refusal::Size)?;
        if !(1..=MAX_BODY).contains(&len) {
            return Err(Refusal::Size);
        }
        let mut body = Vec::new();
        body.try_reserve_exact(len).map_err(|_| Refusal::Size)?;
        body.resize(len, 0);
        input
            .read_exact(&mut body)
            .map_err(|_| Refusal::Malformed)?;
        let mut extra = [0];
        if input.read(&mut extra).map_err(|_| Refusal::Malformed)? != 0 {
            return Err(Refusal::Malformed);
        }
        let claims = Claims::decode(&wire).map_err(|_| Refusal::Claims)?;
        let hash: [u8; 32] = Sha256::digest(&body).into();
        let provider: [u8; 32] = Sha256::digest(b"fixture-provider").into();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Refusal::Claims)?
            .as_secs();
        if claims.provider != provider
            || claims.request_sha256 != hash
            || claims.binding.client == [0; 32]
            || claims.binding.session == [0; 24]
            || claims.binding.authorization == [0; 32]
            || claims.conversation == [0; 32]
            || claims.turn == [0; 32]
            || claims.turn_number == 0
            || claims.request_number == 0
            || claims.issued_at > now
            || now >= claims.expires_at
            || claims
                .expires_at
                .checked_sub(claims.issued_at)
                .is_none_or(|n| n == 0 || n > MAX_VALIDITY_SECONDS)
        {
            return Err(Refusal::Claims);
        }

        // The sandbox mounts only the freshly generated test key here.
        // Bound input even if the controller supplied a malformed fixture key.
        let mut der = Vec::new();
        std::fs::File::open("/key.der")
            .map_err(|_| Refusal::Signing)?
            .take(49)
            .read_to_end(&mut der)
            .map_err(|_| Refusal::Signing)?;
        if der.len() != 48 {
            return Err(Refusal::Signing);
        }
        let key = ring::sign::any_eddsa_type(&PrivatePkcs8KeyDer::from(der))
            .map_err(|_| Refusal::Signing)?;
        let sig = key
            .choose_scheme(&[SignatureScheme::ED25519])
            .ok_or(Refusal::Signing)?
            .sign(&wire)
            .map_err(|_| Refusal::Signing)?;
        if sig.len() != 64 {
            return Err(Refusal::Signing);
        }
        Ok((wire, sig))
    }

    pub fn run() -> io::Result<()> {
        let result = evidence(&mut io::stdin().lock());
        let mut out = io::stdout().lock();
        out.write_all(MAGIC)?;
        match result {
            Ok((wire, sig)) => {
                out.write_all(&[0, SIGN])?;
                out.write_all(&wire)?;
                out.write_all(&sig)?;
            }
            Err(reason) => out.write_all(&[reason as u8, 0])?,
        }
        out.flush()
    }
}

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    match fixture::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(_) => std::process::ExitCode::FAILURE,
    }
}
