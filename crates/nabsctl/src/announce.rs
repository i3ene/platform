//! `nabsctl announce`: let the desktop launcher on other computers find this server by
//! multicast DNS. Only name, address and port are sent, only while the server answers, and
//! only for an installation that other computers may reach. Finding a server never makes
//! anyone trust it: the launcher checks its certificate as for a typed address.

use std::{
    net::{IpAddr, SocketAddr, TcpStream},
    path::Path,
    thread,
    time::{Duration, Instant},
};

use mdns_sd::{HostnameResolutionEvent, IfKind, IfPredicate, ServiceDaemon, ServiceInfo};

use crate::stack::{Stack, StackError};

const SERVICE: &str = "_nabs._tcp.local.";
/// Raised only when an older launcher could no longer read what is sent.
const PROTOCOL: &str = "1";
const PAUSE: Duration = Duration::from_secs(5);

/// Announce the server until the process is stopped.
pub fn serve(root: &Path, platform: &Path) -> Result<(), StackError> {
    let stack = Stack::open(root, platform)?;
    let (host, port, listen) = stack.address();
    if listen.is_loopback() {
        return Err(StackError::NotInNetwork);
    }
    let failed = |error: mdns_sd::Error| StackError::Announcement(error.to_string());
    let daemon = ServiceDaemon::new().map_err(failed)?;
    daemon
        .disable_interface(IfKind::Predicate(IfPredicate::new(move |interface| {
            !reaches_server(&interface.name, interface.ip(), listen)
        })))
        .map_err(failed)?;
    let local = if listen.is_unspecified() {
        IpAddr::from([127, 0, 0, 1])
    } else {
        listen
    };
    let mut announced: Option<String> = None;
    loop {
        let answers =
            TcpStream::connect_timeout(&SocketAddr::new(local, port), Duration::from_secs(2))
                .is_ok();
        match &announced {
            None if answers => {
                let own_name = host.ends_with(".local") && !is_known(&daemon, host);
                let service = service(host, port, own_name).map_err(failed)?;
                announced = Some(service.get_fullname().to_owned());
                daemon.register(service).map_err(failed)?;
                eprintln!("Announcing {host} in the local network");
            }
            Some(name) if !answers => {
                daemon.unregister(name).map_err(failed)?;
                announced = None;
                eprintln!("The server does not answer; no longer announcing it");
            }
            _ => {}
        }
        thread::sleep(PAUSE);
    }
}

/// Whether the network behind an interface reaches the server. Networks of containers and
/// virtual machines on this host do not count.
fn reaches_server(name: &str, address: IpAddr, listen: IpAddr) -> bool {
    let virtual_network = ["docker", "br-", "veth", "virbr"]
        .iter()
        .any(|prefix| name.starts_with(prefix));
    address.is_ipv4()
        && !address.is_loopback()
        && !virtual_network
        && (listen.is_unspecified() || listen == address)
}

/// Someone, usually the system's own multicast DNS, already answers for this name.
fn is_known(daemon: &ServiceDaemon, host: &str) -> bool {
    let end = Instant::now() + Duration::from_secs(3);
    let Ok(answers) = daemon.resolve_hostname(&format!("{host}."), Some(2000)) else {
        return false;
    };
    while let Ok(event) = answers.recv_deadline(end) {
        match event {
            HostnameResolutionEvent::AddressesFound(..) => return true,
            HostnameResolutionEvent::SearchTimeout(_) => return false,
            _ => {}
        }
    }
    false
}

/// With `own_name`, the server's name itself gets an address, so that computers without any
/// other name service open it too.
fn service(host: &str, port: u16, own_name: bool) -> Result<ServiceInfo, mdns_sd::Error> {
    let label = host.split('.').next().unwrap_or(host);
    let target = if own_name {
        format!("{host}.")
    } else {
        format!("{label}-nabs.local.")
    };
    let mut service = ServiceInfo::new(
        SERVICE,
        label,
        &target,
        "",
        port,
        &[("v", PROTOCOL), ("host", host)][..],
    )?
    .enable_addr_auto();
    service.set_other_ttl(120)?;
    Ok(service)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_address_is_announced() {
        let service = service("nabs-shop.local", 8443, true).unwrap();
        assert_eq!(service.get_fullname(), "nabs-shop._nabs._tcp.local.");
        assert_eq!(service.get_hostname(), "nabs-shop.local.");
        assert_eq!(service.get_port(), 8443);
        let sent: Vec<_> = service
            .get_properties()
            .iter()
            .map(|property| (property.key(), property.val_str()))
            .collect();
        assert_eq!(sent, [("v", "1"), ("host", "nabs-shop.local")]);
    }

    #[test]
    fn a_name_that_others_resolve_is_left_to_them() {
        for host in ["nabs.example.com", "shop.local"] {
            let service = service(host, 443, false).unwrap();
            assert_ne!(service.get_hostname(), format!("{host}."));
            assert_eq!(service.get_property_val_str("host"), Some(host));
        }
    }

    #[test]
    fn container_networks_and_other_addresses_are_left_out() {
        let any = IpAddr::from([0, 0, 0, 0]);
        let shop = IpAddr::from([192, 168, 1, 5]);
        assert!(reaches_server("enp3s0", shop, any));
        assert!(reaches_server("enp3s0", shop, shop));
        assert!(!reaches_server("wlp2s0", [192, 168, 2, 5].into(), shop));
        for (name, address) in [
            ("lo", IpAddr::from([127, 0, 0, 1])),
            ("docker0", [172, 17, 0, 1].into()),
            ("br-0a1b2c", [172, 18, 0, 1].into()),
        ] {
            assert!(!reaches_server(name, address, any), "{name}");
        }
    }
}
