//! Who is asking, and limits on how often they may.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::HeaderMap;
use axum::http::request::Parts;

use crate::error::{ApiError, ApiResult};

/// The address a request came from. For IPv6 only the network part, because one
/// connection usually gets a whole network of addresses to choose from.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Visitor(IpAddr);

impl Visitor {
    /// A reverse proxy reports the visitor in X-Forwarded-For. Anyone can send that header,
    /// so it only counts when the connection comes from this computer or a private network.
    /// Proxies append to it, so the last entry is the one written by our own.
    fn new(peer: IpAddr, headers: &HeaderMap) -> Self {
        let peer = peer.to_canonical();
        let private = match peer {
            IpAddr::V4(ip) => ip.is_loopback() || ip.is_private(),
            IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local(),
        };
        let reported = || {
            let value = headers.get_all("x-forwarded-for").iter().next_back()?.to_str().ok()?;
            value.rsplit(',').next()?.trim().parse().ok()
        };
        let address = if private { reported().unwrap_or(peer) } else { peer };
        Self(match address.to_canonical() {
            IpAddr::V6(ip) => Ipv6Addr::from_bits(ip.to_bits() >> 64 << 64).into(),
            v4 => v4,
        })
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Visitor {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> ApiResult<Self> {
        let ConnectInfo(peer) = ConnectInfo::<SocketAddr>::from_request_parts(parts, state)
            .await
            .map_err(ApiError::internal)?;
        Ok(Self::new(peer.ip(), &parts.headers))
    }
}

/// How often each visitor may do something within a time that starts with the first attempt.
/// Kept in memory, so a restart forgets the attempts.
pub struct Limit {
    max: u32,
    window: Duration,
    attempts: Mutex<HashMap<Visitor, (u32, Instant)>>,
}

impl Limit {
    pub fn new(max: u32, window: Duration) -> Self {
        Self { max, window, attempts: Mutex::default() }
    }

    /// Counts an attempt, or refuses it for the given reason.
    pub fn attempt(&self, visitor: Visitor, reason: &str) -> ApiResult<()> {
        let mut attempts = self.attempts.lock().map_err(ApiError::internal)?;
        attempts.retain(|_, (_, first)| first.elapsed() < self.window);
        let (count, first) = attempts.entry(visitor).or_insert((0, Instant::now()));
        if *count >= self.max {
            let minutes = self.window.saturating_sub(first.elapsed()).as_secs().div_ceil(60).max(1);
            let (number, unit) =
                if minutes > 90 { (minutes.div_ceil(60), "hour") } else { (minutes, "minute") };
            let plural = if number == 1 { "" } else { "s" };
            return Err(ApiError::too_many_requests(format!(
                "{reason} Please try again in {number} {unit}{plural}."
            )));
        }
        *count += 1;
        Ok(())
    }

    /// Takes one attempt back, because it should not count after all.
    pub fn forgive(&self, visitor: Visitor) -> ApiResult<()> {
        let mut attempts = self.attempts.lock().map_err(ApiError::internal)?;
        if let Some((count, _)) = attempts.get_mut(&visitor) {
            *count = count.saturating_sub(1);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visitor(peer: &str, reported: &[&str]) -> String {
        let mut headers = HeaderMap::new();
        for value in reported {
            headers.append("x-forwarded-for", value.parse().unwrap());
        }
        Visitor::new(peer.parse().unwrap(), &headers).0.to_string()
    }

    #[test]
    fn only_a_nearby_proxy_may_report_the_visitor() {
        assert_eq!(visitor("127.0.0.1", &["203.0.113.7"]), "203.0.113.7");
        assert_eq!(visitor("172.18.0.1", &["203.0.113.7"]), "203.0.113.7");
        assert_eq!(visitor("198.51.100.1", &["203.0.113.7"]), "198.51.100.1");
        assert_eq!(visitor("127.0.0.1", &[]), "127.0.0.1");
        assert_eq!(visitor("127.0.0.1", &["nonsense"]), "127.0.0.1");
    }

    #[test]
    fn addresses_made_up_by_the_visitor_are_ignored() {
        assert_eq!(visitor("127.0.0.1", &["1.1.1.1, 203.0.113.7"]), "203.0.113.7");
        assert_eq!(visitor("127.0.0.1", &["1.1.1.1", "203.0.113.7"]), "203.0.113.7");
    }

    #[test]
    fn an_ipv6_network_is_one_visitor() {
        assert_eq!(visitor("2001:db8:1:2:3:4:5:6", &[]), "2001:db8:1:2::");
        assert_eq!(visitor("::ffff:198.51.100.1", &[]), "198.51.100.1");
    }
}
