use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};

#[derive(Default)]
pub struct OscUdpSender {
    socket: Option<UdpSocket>,
    target: Option<(String, u16, SocketAddr)>,
}

impl OscUdpSender {
    pub fn send(&mut self, host: &str, port: u16, payload: &[u8]) -> io::Result<()> {
        let address = match &self.target {
            Some((cached_host, cached_port, address))
                if cached_host == host && *cached_port == port =>
            {
                *address
            }
            _ => {
                let address =
                    select_target_addr((host, port).to_socket_addrs()?).ok_or_else(|| {
                        io::Error::new(io::ErrorKind::NotFound, "OSC host did not resolve")
                    })?;
                self.target = Some((host.to_string(), port, address));
                address
            }
        };
        let socket = match &mut self.socket {
            Some(socket)
                if socket
                    .local_addr()
                    .is_ok_and(|local| local.is_ipv4() == address.is_ipv4()) =>
            {
                socket
            }
            socket => {
                let unspecified: IpAddr = if address.is_ipv4() {
                    Ipv4Addr::UNSPECIFIED.into()
                } else {
                    Ipv6Addr::UNSPECIFIED.into()
                };
                socket.insert(UdpSocket::bind((unspecified, 0))?)
            }
        };
        socket.send_to(payload, address).map(|_| ())
    }
}

fn select_target_addr(addrs: impl IntoIterator<Item = SocketAddr>) -> Option<SocketAddr> {
    addrs.into_iter().min_by_key(SocketAddr::is_ipv6)
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
    use std::time::Duration;

    use super::{select_target_addr, OscUdpSender};

    #[test]
    fn prefers_ipv4_when_hostname_resolves_to_both_families() {
        let ipv6 = SocketAddr::from((Ipv6Addr::LOCALHOST, 9000));
        let ipv4 = SocketAddr::from((Ipv4Addr::LOCALHOST, 9000));

        assert_eq!(select_target_addr([ipv6, ipv4]), Some(ipv4));
        assert_eq!(select_target_addr([ipv6]), Some(ipv6));
        assert_eq!(select_target_addr(std::iter::empty()), None);
    }

    #[test]
    fn sends_to_ipv4_localhost_and_switches_socket_family_for_ipv6() {
        let v4_listener = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        v4_listener
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let v4_port = v4_listener.local_addr().unwrap().port();

        let mut sender = OscUdpSender::default();
        sender.send("localhost", v4_port, b"ping-v4").unwrap();
        let mut buf = [0u8; 32];
        let (len, _) = v4_listener.recv_from(&mut buf).unwrap();
        assert_eq!(&buf[..len], b"ping-v4");

        if let Ok(v6_listener) = UdpSocket::bind((Ipv6Addr::LOCALHOST, 0)) {
            v6_listener
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            let v6_port = v6_listener.local_addr().unwrap().port();

            sender.send("::1", v6_port, b"ping-v6").unwrap();
            let (len, _) = v6_listener.recv_from(&mut buf).unwrap();
            assert_eq!(&buf[..len], b"ping-v6");
        }
    }
}
