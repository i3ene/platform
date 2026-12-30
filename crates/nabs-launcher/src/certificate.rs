//! A server's own certificate authority and the short code with which people compare it.

use sha2::{Digest, Sha256};

/// A DER certificate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Certificate(Vec<u8>);

impl Certificate {
    pub fn new(der: Vec<u8>) -> Self {
        Self(der)
    }

    pub fn der(&self) -> &[u8] {
        &self.0
    }

    /// SHA-256 in lowercase hex.
    pub fn fingerprint(&self) -> String {
        Sha256::digest(&self.0)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// The first 80 bits of the fingerprint in groups of four: short enough to read out, and
    /// far too long for someone to make another certificate with the same code.
    pub fn security_code(&self) -> String {
        let hex = self.fingerprint().to_ascii_uppercase();
        (0..5)
            .map(|group| &hex[group * 4..group * 4 + 4])
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_security_code_starts_the_fingerprint() {
        // SHA-256 of the empty input.
        let certificate = Certificate::new(Vec::new());
        assert!(
            certificate
                .fingerprint()
                .starts_with("e3b0c44298fc1c149afb")
        );
        assert_eq!(certificate.security_code(), "E3B0 C442 98FC 1C14 9AFB");
    }
}
