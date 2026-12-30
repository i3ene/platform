//! Servers in the local network, announced by `nabsctl announce`. An announcement is only a
//! suggestion from the network: it fills in an address that is then checked like a typed one.

use std::{collections::BTreeMap, net::Ipv4Addr};

use mdns_sd::{IfKind, ResolvedService, ServiceDaemon, ServiceEvent, instance_name_unescaped};

use crate::address::Address;

const SERVICE: &str = "_nabs._tcp.local.";
const PROTOCOL: &str = "1";
/// More than any real network has; a noisy one must not fill the window.
const MOST: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discovered {
    pub name: String,
    pub address: Address,
    /// For computers that do not resolve the server's name themselves.
    pub ip: Option<Ipv4Addr>,
}

/// Replaced in tests of the windows.
pub trait Discovery: Send + Sync {
    /// Report all servers known so far whenever that changes, until the search is dropped.
    /// `None` when this computer or its network does not allow it.
    fn search(&self, report: Box<dyn Fn(Vec<Discovered>) + Send>) -> Option<Search>;
}

/// Ends when dropped.
pub struct Search(#[cfg_attr(test, allow(dead_code))] Option<ServiceDaemon>);

impl Search {
    #[cfg(test)]
    pub fn finished() -> Self {
        Self(None)
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        if let Some(daemon) = &self.0 {
            let _ = daemon.shutdown();
        }
    }
}

pub struct Mdns;

impl Discovery for Mdns {
    fn search(&self, report: Box<dyn Fn(Vec<Discovered>) + Send>) -> Option<Search> {
        let daemon = ServiceDaemon::new().ok()?;
        daemon.disable_interface(IfKind::IPv6).ok()?;
        let events = daemon.browse(SERVICE).ok()?;
        std::thread::spawn(move || {
            let mut servers = BTreeMap::new();
            while let Ok(event) = events.recv() {
                match event {
                    ServiceEvent::ServiceResolved(service) => {
                        let name = service.get_fullname().to_owned();
                        match read(&service) {
                            Some(server) if servers.len() < MOST || servers.contains_key(&name) => {
                                servers.insert(name, server);
                            }
                            _ => {
                                servers.remove(&name);
                            }
                        }
                    }
                    ServiceEvent::ServiceRemoved(_, name) => {
                        servers.remove(&name);
                    }
                    _ => continue,
                }
                report(servers.values().cloned().collect());
            }
        });
        Some(Search(Some(daemon)))
    }
}

fn read(service: &ResolvedService) -> Option<Discovered> {
    let mut addresses: Vec<_> = service.get_addresses_v4().into_iter().collect();
    addresses.sort();
    announced(
        service.get_fullname(),
        service.get_property_val_str("v")?,
        service.get_property_val_str("host")?,
        service.get_port(),
        addresses.first().copied(),
    )
}

/// Everything here is text from the network: the address must be valid and the name is
/// shortened to plain characters.
fn announced(
    fullname: &str,
    protocol: &str,
    host: &str,
    port: u16,
    ip: Option<Ipv4Addr>,
) -> Option<Discovered> {
    if protocol != PROTOCOL {
        return None;
    }
    let address = Address::new(host, port).ok()?;
    let name: String = instance_name_unescaped(fullname)
        .trim_end_matches(SERVICE)
        .trim_end_matches('.')
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '(' | ')'))
        .take(40)
        .collect();
    Some(Discovered {
        name: if name.trim().is_empty() {
            address.host().to_owned()
        } else {
            name
        },
        address,
        ip,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_announcement_becomes_an_address_to_check() {
        let ip = Some(Ipv4Addr::new(192, 168, 1, 5));
        assert_eq!(
            announced("shop (2)._nabs._tcp.local.", "1", "shop.local", 443, ip),
            Some(Discovered {
                name: "shop (2)".into(),
                address: Address::new("shop.local", 443).unwrap(),
                ip,
            })
        );
    }

    #[test]
    fn text_from_the_network_cannot_do_harm() {
        for host in [
            "shop.local/evil",
            "a b",
            "x';rm -rf ~;'",
            "user@shop",
            "",
            "\u{202e}x.local",
        ] {
            assert_eq!(announced("a._nabs._tcp.local.", "1", host, 443, None), None);
        }
        assert_eq!(
            announced("a._nabs._tcp.local.", "2", "a.local", 443, None),
            None
        );
        assert_eq!(
            announced("a._nabs._tcp.local.", "1", "a.local", 0, None),
            None
        );
        let long = format!("\u{202e}<b>\n{}._nabs._tcp.local.", "x".repeat(200));
        let name = announced(&long, "1", "a.local", 443, None).unwrap().name;
        assert_eq!(name, format!("b{}", "x".repeat(39)));
        let empty = announced("\n._nabs._tcp.local.", "1", "a.local", 443, None);
        assert_eq!(empty.unwrap().name, "a.local");
    }
}
