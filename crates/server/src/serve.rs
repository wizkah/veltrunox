//! Binds an address and serves routes on it, over HTTPS or HTTP.

use crate::tls::Tls;
use axum::{Router, http::HeaderValue};
use socket2::{Domain, Protocol, Socket, Type};
use std::{
    future::Future,
    io,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener},
};
use tower_http::{compression::CompressionLayer, cors::CorsLayer};

/// Binds at once, so a busy port is reported to the caller, and returns the
/// bound address with the future that serves until it is dropped. HTTPS if a
/// certificate is prepared, else HTTP. The future needs a Tokio runtime.
pub fn listen(
    address: &str,
    routes: Router,
    tls: Option<Tls>,
) -> io::Result<(
    SocketAddr,
    impl Future<Output = io::Result<()>> + Send + use<>,
)> {
    serve_on(TcpListener::bind(address)?, routes, tls)
}

/// Binds the port on every address of both IPv4 and IPv6. A name in the local
/// network may resolve to an IPv6 address only, so IPv4 alone is not enough;
/// Windows binds `[::]` to IPv6 only unless told otherwise. Falls back to IPv4
/// where the system has no IPv6. Windows lets the dual-stack bind succeed while
/// another program holds the IPv4 port, so that is checked first.
pub fn bind_any(port: u16) -> io::Result<TcpListener> {
    if port != 0 {
        drop(TcpListener::bind((Ipv4Addr::UNSPECIFIED, port))?);
    }
    let both = || -> io::Result<TcpListener> {
        let socket = Socket::new(Domain::IPV6, Type::STREAM, Some(Protocol::TCP))?;
        socket.set_only_v6(false)?;
        #[cfg(not(windows))]
        socket.set_reuse_address(true)?;
        socket.bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)).into())?;
        socket.listen(1024)?;
        Ok(socket.into())
    };
    match both() {
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => Err(error),
        Err(_) => TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)),
        bound => bound,
    }
}

/// Serves on a bound listener, as [`listen`] does.
pub fn serve_on(
    listener: TcpListener,
    routes: Router,
    tls: Option<Tls>,
) -> io::Result<(
    SocketAddr,
    impl Future<Output = io::Result<()>> + Send + use<>,
)> {
    listener.set_nonblocking(true)?;
    let local = listener.local_addr()?;
    let serving = async move {
        let Some(tls) = tls else {
            let listener = tokio::net::TcpListener::from_std(listener)?;
            return axum::serve(listener, routes.layer(CompressionLayer::new())).await;
        };
        let routes = tls.with_ca_download(routes).layer(CompressionLayer::new());
        let server = axum_server::from_tcp_rustls(listener, tls.config.clone())?;
        tls.keep_current();
        server.serve(routes.into_make_service()).await
    };
    Ok((local, serving))
}

/// Allows exactly one browser origin when configured; otherwise no cross-origin access.
pub fn with_cors(router: Router, allowed_origin: Option<&str>) -> Router {
    match allowed_origin.and_then(|origin| origin.parse::<HeaderValue>().ok()) {
        Some(origin) => router.layer(CorsLayer::new().allow_origin(origin)),
        None => router,
    }
}
