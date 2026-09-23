use std::net::SocketAddr;

pub fn peer_ip(addr: Option<SocketAddr>) -> Option<String> { addr.map(|value| value.ip().to_string()) }

pub fn access_host() -> String {
    let host = std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|socket| {
            socket.connect("8.8.8.8:80")?;
            socket.local_addr()
        })
        .map(|address| address.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".into());
    host
}
