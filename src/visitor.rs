//! Who is asking, and how many wrong passwords came from there.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::HeaderMap;
use axum::http::request::Parts;

use crate::error::{ApiError, ApiResult};

const MAX_FAILURES: u32 = 10;
const WINDOW: Duration = Duration::from_secs(15 * 60);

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

/// Wrong passwords per visitor, each with the time of the first one. Kept in memory, so a
/// restart forgets them.
#[derive(Default)]
pub struct Failures(Mutex<HashMap<Visitor, (u32, Instant)>>);

impl Failures {
    /// Counts the attempt as failed until `succeeded` takes it back, so that many attempts at
    /// once cannot get past the limit while their passwords are still being checked.
    pub fn attempt(&self, visitor: Visitor) -> ApiResult<()> {
        let mut failures = self.0.lock().map_err(ApiError::internal)?;
        failures.retain(|_, (_, first)| first.elapsed() < WINDOW);
        let (count, first) = failures.entry(visitor).or_insert((0, Instant::now()));
        if *count >= MAX_FAILURES {
            let minutes = WINDOW.saturating_sub(first.elapsed()).as_secs().div_ceil(60).max(1);
            let unit = if minutes == 1 { "minute" } else { "minutes" };
            return Err(ApiError::too_many_requests(format!(
                "Too many wrong passwords. Please try again in {minutes} {unit}."
            )));
        }
        *count += 1;
        Ok(())
    }

    pub fn succeeded(&self, visitor: Visitor) -> ApiResult<()> {
        if let Some((count, _)) = self.0.lock().map_err(ApiError::internal)?.get_mut(&visitor) {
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
