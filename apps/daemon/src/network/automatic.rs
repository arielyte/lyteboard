//! Conservative Linux interface selection. Never binds a wildcard or chooses between LANs.
use lyteboard_core::peer::lan::{self, Listener};
use std::{
    collections::BTreeMap,
    net::{IpAddr, SocketAddr},
};
pub(super) const PORT: u16 = 47851;
#[derive(Clone)]
pub(super) struct Candidate {
    pub name: String,
    pub ip: IpAddr,
    pub active: bool,
    pub physical: bool,
    pub p2p: bool,
}
pub(super) fn load() -> Vec<Candidate> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .map(|i| Candidate {
            active: i.is_oper_up(),
            physical: std::path::Path::new("/sys/class/net")
                .join(&i.name)
                .join("device")
                .exists(),
            p2p: i.is_p2p,
            ip: i.ip(),
            name: i.name,
        })
        .collect()
}
fn suitable(c: &Candidate) -> bool {
    let name = c.name.to_lowercase();
    c.active
        && c.physical
        && !c.p2p
        && ![
            "lo",
            "docker",
            "veth",
            "br-",
            "virbr",
            "vmnet",
            "vbox",
            "tun",
            "tap",
            "wg",
            "tailscale",
            "zt",
            "utun",
            "wwan",
            "rmnet",
        ]
        .iter()
        .any(|prefix| name.starts_with(prefix))
        && match c.ip {
            IpAddr::V4(ip) => {
                ip.is_private()
                    && !ip.is_loopback()
                    && !ip.is_unspecified()
                    && !ip.is_multicast()
                    && !ip.is_link_local()
                    && ip.octets()[0] != 0
                    && ip.octets()[0] < 224
            }
            IpAddr::V6(ip) => {
                ip.is_unique_local()
                    && !ip.is_loopback()
                    && !ip.is_unspecified()
                    && !ip.is_multicast()
                    && !ip.is_unicast_link_local()
            }
        }
}
pub(super) fn select(candidates: &[Candidate]) -> Result<IpAddr, &'static str> {
    let mut interfaces: BTreeMap<&str, Vec<IpAddr>> = BTreeMap::new();
    for c in candidates.iter().filter(|c| suitable(c)) {
        let addresses = interfaces.entry(&c.name).or_default();
        if !addresses.contains(&c.ip) {
            addresses.push(c.ip);
        }
    }
    if interfaces.len() > 1 {
        return Err(
            "More than one LAN connection is active. Disconnect the unused connection or choose your LAN address in Settings → Advanced networking.",
        );
    }
    let Some(addresses) = interfaces.values().next() else {
        return Err(
            "No suitable LAN connection. Connect to Wi-Fi or Ethernet, then retry. Virtual/VPN-only connections require an explicit address in Advanced networking.",
        );
    };
    let ipv4: Vec<_> = addresses
        .iter()
        .filter(|ip| ip.is_ipv4())
        .copied()
        .collect();
    let preferred = if ipv4.is_empty() {
        addresses.as_slice()
    } else {
        &ipv4
    };
    if preferred.len() != 1 {
        return Err(
            "This LAN connection has multiple addresses. Choose its address in Settings → Advanced networking.",
        );
    }
    Ok(preferred[0])
}
pub(super) async fn bind(ip: IpAddr) -> Result<Listener, lan::Error> {
    bind_preferred(ip, PORT).await
}
async fn bind_preferred(ip: IpAddr, port: u16) -> Result<Listener, lan::Error> {
    match Listener::bind(Some(SocketAddr::new(ip, port))).await {
        Err(lan::Error::Io(e)) if e.kind() == std::io::ErrorKind::AddrInUse => {
            Listener::bind(Some(SocketAddr::new(ip, 0))).await
        }
        result => result,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn nic(name: &str, ip: &str) -> Candidate {
        Candidate {
            name: name.into(),
            ip: ip.parse().unwrap(),
            active: true,
            physical: true,
            p2p: false,
        }
    }
    #[test]
    fn physical_virtual_and_ambiguous_selection() {
        let wifi = nic("wlan0", "192.168.1.4");
        assert_eq!(select(std::slice::from_ref(&wifi)).unwrap(), wifi.ip);
        for name in ["lo", "docker0", "vmnet8", "veth1", "br-test", "tun0", "wg0"] {
            assert!(select(&[nic(name, "192.168.1.5")]).is_err());
        }
        for ip in [
            "127.0.0.1",
            "0.0.0.0",
            "169.254.1.2",
            "224.0.0.1",
            "fe80::1",
            "8.8.8.8",
            "2001:db8::1",
        ] {
            assert!(select(&[nic("eth0", ip)]).is_err());
        }
        for ip in ["8.8.8.8", "2001:db8::1"] {
            assert!(select(&[nic("eth0", ip)]).is_err());
        }
        assert_eq!(
            select(&[nic("wlan0", "fd00::1")]).unwrap(),
            "fd00::1".parse::<IpAddr>().unwrap()
        );
        let mut tunnel = wifi.clone();
        tunnel.p2p = true;
        assert!(select(&[tunnel]).is_err());
        let mut virtual_nic = nic("eth99", "10.0.0.1");
        virtual_nic.physical = false;
        assert_eq!(select(&[wifi.clone(), virtual_nic]).unwrap(), wifi.ip);
        assert!(select(&[wifi.clone(), nic("enp1s0", "192.168.2.1")]).is_err());
        assert_eq!(
            select(&[wifi.clone(), nic("wlan0", "fd00::1")]).unwrap(),
            wifi.ip
        );
        assert!(select(&[wifi.clone(), nic("wlan0", "192.168.1.5")]).is_err());
        let mut down = wifi;
        down.active = false;
        assert!(select(&[down]).is_err());
    }
    #[test]
    fn dhcp_and_network_loss_are_recomputed() {
        assert_ne!(
            select(&[nic("wlan0", "192.168.1.2")]).unwrap(),
            select(&[nic("wlan0", "192.168.2.3")]).unwrap()
        );
        assert!(select(&[]).is_err());
    }
    #[tokio::test]
    async fn worker_fails_closed_after_missing_ambiguous_or_unsuitable_interface() {
        use super::super::{ClipboardWrites, History, Preferences, Worker};
        use lyteboard_core::peer::{DeviceIdentity, Endpoint};
        use std::rc::Rc;
        tokio::task::LocalSet::new()
            .run_until(async {
                let preferences = Preferences::load(None);
                let history = History::start(None, preferences.clone()).unwrap();
                let mut worker =
                    Worker::new(None, history, ClipboardWrites::default(), preferences);
                worker.automatic = true;
                worker.discovery_enabled = false;
                let endpoint = Rc::new(Endpoint::new_lan(DeviceIdentity::generate().unwrap()));
                // Missing/ambiguous topology never leaves a stale listener/invitation exposed.
                worker.refresh_automatic_from(&endpoint, &[]).await.unwrap();
                assert!(worker.listener().local_addr().unwrap().ip().is_loopback());
                assert!(worker.network_problem.is_some());
                assert!(
                    !worker
                        .activity
                        .borrow()
                        .networks
                        .contains("10.254.254.254:47851".parse().unwrap())
                );
                let candidates = [
                    nic("wlan0", "10.254.254.254"),
                    nic("enp0", "10.254.254.253"),
                ];
                worker
                    .refresh_automatic_from(&endpoint, &candidates)
                    .await
                    .unwrap();
                assert!(
                    worker
                        .network_problem
                        .as_deref()
                        .unwrap()
                        .contains("More than one")
                );
                // An unsuitable wildcard address must remain local-only.
                worker
                    .refresh_automatic_from(&endpoint, &[nic("wlan0", "0.0.0.0")])
                    .await
                    .unwrap();
                assert!(worker.listener().local_addr().unwrap().ip().is_loopback());
                if let Some((_, task)) = worker.listener.take() {
                    task.abort();
                }
            })
            .await;
    }

    #[tokio::test]
    async fn occupied_port_falls_back_on_same_interface_and_qr_matches_listener() {
        use lyteboard_core::peer::{DeviceIdentity, Endpoint};
        let ip = "127.0.0.1".parse().unwrap();
        let occupied = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap();
        let port = occupied.local_addr().unwrap().port();
        let listener = bind_preferred(ip, port).await.unwrap();
        assert_eq!(listener.local_addr().unwrap().ip(), ip);
        assert_ne!(listener.local_addr().unwrap().port(), port);
        let endpoint = Endpoint::new_lan(DeviceIdentity::generate().unwrap());
        let qr = listener.invite(&endpoint).unwrap();
        let invite = lyteboard_protocol::peer::LanInvite::decode_qr(qr.as_str()).unwrap();
        assert_eq!(invite.address, listener.local_addr().unwrap());
        drop(occupied);
        let stable = bind_preferred(ip, port).await.unwrap();
        assert_eq!(stable.local_addr().unwrap().port(), port);
        assert!(bind("0.0.0.0".parse().unwrap()).await.is_err());
    }
}
