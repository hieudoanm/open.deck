//! Self-signed TLS so the web UI is a secure context — required for the
//! Screen Wake Lock API (iOS Safari only exposes it over HTTPS).
//!
//! The cert is generated once and persisted under the per-user data dir so
//! phones only need to trust it a single time.

use std::fs;
use std::net::IpAddr;
use std::path::PathBuf;

use anyhow::{Context, Result};
use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair};
use tracing::info;

/// On-disk + in-memory form of the persisted self-signed certificate.
pub struct CertFiles {
    pub cert_pem: PathBuf,
    pub key_pem: PathBuf,
    /// DER bytes served at `/opendeck-cert.cer` for phone installation.
    pub cert_der: Vec<u8>,
}

fn cert_dir() -> Result<PathBuf> {
    let dir = dirs::data_dir()
        .context("cannot determine user data directory")?
        .join("opendeck");
    fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    // The dir holds the TLS private key — keep it owner-only.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(dir)
}

/// Load the persisted cert, generating a new self-signed CA cert on first
/// run. `lan_ip` is added as a SAN so `https://<lan-ip>:<port>` validates
/// once the cert is trusted on the device.
pub fn ensure(lan_ip: Option<IpAddr>) -> Result<CertFiles> {
    let dir = cert_dir()?;
    let cert_pem = dir.join("cert.pem");
    let key_pem = dir.join("key.pem");
    let cert_der_path = dir.join("cert.der");

    if cert_pem.exists() && key_pem.exists() {
        let pem = fs::read(&cert_pem).context("cannot read cert.pem")?;
        let der = if cert_der_path.exists() {
            fs::read(&cert_der_path).context("cannot read cert.der")?
        } else {
            let mut rd = std::io::BufReader::new(pem.as_slice());
            let certs = rustls_pemfile::certs(&mut rd)
                .collect::<std::io::Result<Vec<_>>>()
                .context("cannot parse cert.pem")?;
            certs
                .into_iter()
                .next()
                .context("cert.pem contains no certificate")?
                .as_ref()
                .to_vec()
        };
        return Ok(CertFiles {
            cert_pem,
            key_pem,
            cert_der: der,
        });
    }

    let mut names = vec![
        "localhost".to_string(),
        "127.0.0.1".to_string(),
        "::1".to_string(),
    ];
    if let Some(ip) = lan_ip {
        names.push(ip.to_string());
    }

    let mut params = CertificateParams::new(names).context("invalid SANs")?;
    params
        .distinguished_name
        .push(rcgen::DnType::CommonName, "OpenDeck");
    // pathLenConstraint 0: the cert may anchor TLS but must not sign
    // further subordinate CAs.
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    let key = KeyPair::generate().context("cannot generate TLS key")?;
    let cert = params
        .self_signed(&key)
        .context("cannot self-sign TLS certificate")?;

    fs::write(&cert_pem, cert.pem()).context("cannot write cert.pem")?;
    fs::write(&key_pem, key.serialize_pem()).context("cannot write key.pem")?;
    fs::write(&cert_der_path, cert.der().as_ref()).context("cannot write cert.der")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&key_pem, fs::Permissions::from_mode(0o600))?;
    }

    info!(dir = %dir.display(), "generated self-signed TLS certificate");
    Ok(CertFiles {
        cert_pem,
        key_pem,
        cert_der: cert.der().as_ref().to_vec(),
    })
}
