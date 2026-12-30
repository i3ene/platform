//! The address of a server as a person types or pastes it, reduced to host and port.

use std::fmt;

use thiserror::Error;

/// `https://host[:port]` and nothing else: no path, no sign-in data, no other scheme.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Address {
    host: String,
    port: u16,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum AddressError {
    #[error("the address is empty")]
    Empty,
    #[error("only https addresses are accepted")]
    NotHttps,
    #[error("the address must not contain a user name or password")]
    SignInData,
    #[error("the address is not valid")]
    Invalid,
}

impl Address {
    pub fn parse(text: &str) -> Result<Self, AddressError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AddressError::Empty);
        }
        let rest = match text.split_once("://") {
            Some((scheme, rest)) if scheme.eq_ignore_ascii_case("https") => rest,
            Some(_) => return Err(AddressError::NotHttps),
            None => text,
        };
        // People copy the address of the page they are on, so a path is dropped.
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        if authority.contains('@') {
            return Err(AddressError::SignInData);
        }
        let (host, port) = match authority.split_once(':') {
            Some((host, port)) => (host, parse_port(port)?),
            None => (authority, 443),
        };
        Self::new(host, port)
    }

    pub fn new(host: &str, port: u16) -> Result<Self, AddressError> {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        if port == 0 || !(valid_name(&host) || host.parse::<std::net::Ipv4Addr>().is_ok()) {
            return Err(AddressError::Invalid);
        }
        Ok(Self { host, port })
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The origin as the server's sign-in names it.
    pub fn url(&self) -> String {
        format!("https://{self}")
    }
}

/// What people read: the host, and the port only when it is not the usual one.
impl fmt::Display for Address {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.port {
            443 => formatter.write_str(&self.host),
            port => write!(formatter, "{}:{port}", self.host),
        }
    }
}

fn parse_port(text: &str) -> Result<u16, AddressError> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(AddressError::Invalid);
    }
    text.parse().map_err(|_| AddressError::Invalid)
}

/// A DNS name; its last label is not a number, so that `10.0.0.300` is no name either.
fn valid_name(host: &str) -> bool {
    let label = |label: &str| {
        (1..=63).contains(&label.len())
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    host.len() <= 253
        && host.split('.').all(label)
        && host
            .rsplit('.')
            .next()
            .is_some_and(|last| last.starts_with(|first: char| first.is_ascii_alphabetic()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_people_paste_becomes_host_and_port() {
        for (text, shown) in [
            ("nabs.example.com", "nabs.example.com"),
            (
                " https://NABS.example.com/orders/5?x=1 ",
                "nabs.example.com",
            ),
            ("https://nabs-shop.local:8443/", "nabs-shop.local:8443"),
            ("nabs.example.com:443", "nabs.example.com"),
            ("192.168.1.20:8443", "192.168.1.20:8443"),
        ] {
            let address = Address::parse(text).unwrap();
            assert_eq!(address.to_string(), shown);
            assert_eq!(Address::parse(&address.url()), Ok(address));
        }
    }

    #[test]
    fn unsafe_or_broken_addresses_are_refused() {
        use AddressError::*;
        for (text, error) in [
            ("", Empty),
            ("   ", Empty),
            ("http://nabs.example.com", NotHttps),
            ("javascript://alert(1)", NotHttps),
            ("file:///etc/passwd", NotHttps),
            ("https://admin:secret@nabs.example.com", SignInData),
            ("https://", Invalid),
            ("nabs example.com", Invalid),
            ("nabs.example.com:0", Invalid),
            ("nabs.example.com:99999", Invalid),
            ("nabs.example.com:+44", Invalid),
            ("nabs.example.com;reboot", Invalid),
            ("$(reboot).example.com", Invalid),
            ("-nabs.example.com", Invalid),
            ("nabs..example.com", Invalid),
            ("10.0.0.300", Invalid),
            ("[::1]", Invalid),
        ] {
            assert_eq!(Address::parse(text), Err(error), "{text}");
        }
    }
}
