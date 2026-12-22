//! Linked pictures and sounds (see Assets in a world in docs/server/api-server.md): the server fetches an
//! address a user gives, checks what comes back as it checks an upload, and
//! keeps it, so a player's browser loads nothing from another site. A link
//! can never make the server ask its own network for anything: every
//! address a host turns out to be is checked, at each redirect, and again as
//! the connection is made.

use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::time::Duration;

use url::Url;

use crate::files::MAX_SOUND;

/// How long a fetch has, in all.
const FETCH_SECONDS: u64 = 20;
/// How many redirects are followed.
const REDIRECTS: usize = 5;
/// The longest address taken.
pub const MAX_LINK: usize = 2000;

/// Whether links are fetched, and from where (see `charming-rpg serve`'s
/// `--link-hosts` and `--no-links`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Links {
    /// From any site outside the server's own network.
    #[default]
    Anywhere,
    /// Only from these hosts, and their subdomains.
    Hosts(Vec<String>),
    /// Not at all.
    Off,
    /// From anywhere, the server's own network too, for tests' stand-in
    /// sites. No flag or client reaches it.
    StandIn,
    /// Only from this one host, which may be on the server's own network:
    /// the page's tests' stand-in site, named by a hidden variable of
    /// `charming-rpg serve` which no operator sets.
    OwnHost(String),
}

/// What a fetch brought back, or why it brought nothing.
pub type Fetched = Result<Vec<u8>, String>;

/// Whether an address is one a link may name, in words if not.
pub fn check_address(text: &str, links: &Links) -> Result<Url, String> {
    if *links == Links::Off {
        return Err("this server does not fetch links; upload the file instead".into());
    }
    if text.len() > MAX_LINK {
        return Err(format!("an address can be at most {MAX_LINK} characters"));
    }
    let url = Url::parse(text.trim()).map_err(|_| {
        format!("`{text}` is not an address; give one such as https://example.org/map.png")
    })?;
    if !matches!(url.scheme(), "https" | "http") {
        return Err("only https: and http: addresses are fetched".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("an address with a name or password in it is not fetched".into());
    }
    let host = url
        .host_str()
        .ok_or("that address has no host")?
        .to_ascii_lowercase();
    if let Links::OwnHost(only) = links
        && host != only.to_ascii_lowercase()
    {
        return Err(format!("this server fetches links only from {only}"));
    }
    if let Links::Hosts(allowed) = links {
        let fits = allowed.iter().any(|a| {
            let a = a.trim_start_matches('.').to_ascii_lowercase();
            host == a || host.ends_with(&format!(".{a}"))
        });
        if !fits {
            return Err(format!(
                "this server fetches links only from {}",
                allowed.join(", ")
            ));
        }
    }
    Ok(url)
}

/// A link a person opens, and the server never fetches, such as where a
/// group says when it next meets (see When the group next meets in
/// docs/server/api-server.md): `https` alone, at most `MAX_LINK` characters, with a host and
/// no name or password in it, as it is written once trimmed. Nothing of it
/// is asked for, so any site's will do; the page opens it with nothing of
/// Charming's passed to it.
pub fn opened_link(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("give a link, such as https://calendar.example.org/our-group".into());
    }
    if text.len() > MAX_LINK {
        return Err(format!("a link can be at most {MAX_LINK} characters"));
    }
    if text.chars().any(char::is_whitespace) {
        return Err("a link has no spaces in it".into());
    }
    let url = Url::parse(text).map_err(|_| {
        "that is not a link; give one such as https://calendar.example.org/our-group".to_string()
    })?;
    if url.scheme() != "https" {
        return Err("only an https: link is kept, so it opens safely".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("a link with a name or password in it is not kept".into());
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err("that link has no site in it".into());
    }
    Ok(text.to_string())
}

/// Whether an address is outside the server's own network: not loopback,
/// private, link-local (where cloud servers keep their secrets), shared,
/// multicast, reserved or for documentation.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_public_v4(v4);
            }
            let s = v6.segments();
            // NAT64 and 6to4 carry an IPv4 address inside
            if s[0] == 0x64 && s[1] == 0xff9b && s[2..6] == [0, 0, 0, 0] {
                let [a, b] = s[6].to_be_bytes();
                let [c, d] = s[7].to_be_bytes();
                return is_public_v4(Ipv4Addr::new(a, b, c, d));
            }
            if s[0] == 0x2002 {
                let [a, b] = s[1].to_be_bytes();
                let [c, d] = s[2].to_be_bytes();
                return is_public_v4(Ipv4Addr::new(a, b, c, d));
            }
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                // Unique local, fc00::/7, and link-local, fe80::/10
                || s[0] & 0xfe00 == 0xfc00
                || s[0] & 0xffc0 == 0xfe80
                // IPv4-compatible, ::a.b.c.d
                || s[0..6] == [0, 0, 0, 0, 0, 0]
                // Documentation, 2001:db8::/32
                || (s[0] == 0x2001 && s[1] == 0x0db8))
        }
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_unspecified()
        || ip.is_documentation()
        || a == 0
        // Shared, 100.64.0.0/10
        || (a == 100 && (64..128).contains(&b))
        // Reserved, 240.0.0.0/4
        || a >= 240
        // IETF's, 192.0.0.0/24, and for benchmarks, 198.18.0.0/15
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b == 18 || b == 19)))
}

const OWN_NETWORK: &str = "that address is on the server's own network, so it is not fetched";

/// Resolves a host only to addresses outside the server's own network, as
/// each connection is made, so a host whose addresses change between being
/// checked and being reached is still refused.
struct PublicOnly {
    anywhere: bool,
}

impl ureq::Resolver for PublicOnly {
    fn resolve(&self, netloc: &str) -> std::io::Result<Vec<SocketAddr>> {
        let found: Vec<SocketAddr> = netloc.to_socket_addrs()?.collect();
        if !self.anywhere && found.iter().any(|a| !is_public(a.ip())) {
            return Err(std::io::Error::other(OWN_NETWORK));
        }
        Ok(found)
    }
}

/// Fetches what an address holds, following at most five redirects, each
/// checked as the first was, within 20 seconds and a sound's size.
pub fn fetch(text: &str, links: &Links) -> Fetched {
    let anywhere = matches!(links, Links::StandIn | Links::OwnHost(_));
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(FETCH_SECONDS))
        .redirects(0)
        .user_agent("Charming")
        .resolver(PublicOnly { anywhere })
        .build();
    let mut url = check_address(text, links)?;
    for _ in 0..=REDIRECTS {
        // Said plainly before anything is sent; the resolver checks again
        if !anywhere {
            let host = url.host_str().unwrap_or_default();
            let port = url.port_or_known_default().unwrap_or(443);
            let found: Vec<SocketAddr> = (host.trim_matches(['[', ']']), port)
                .to_socket_addrs()
                .map_err(|_| format!("the site {host} could not be found"))?
                .collect();
            if found.is_empty() || found.iter().any(|a| !is_public(a.ip())) {
                return Err(OWN_NETWORK.into());
            }
        }
        let answer = agent.request_url("GET", &url).call();
        let response = match answer {
            // Sent on: followed by hand, so each address is checked
            Ok(response) | Err(ureq::Error::Status(_, response))
                if (300..400).contains(&response.status()) =>
            {
                let code = response.status();
                let to = response
                    .header("location")
                    .ok_or_else(|| format!("the site answered {code} with nowhere to go"))?;
                let next = url.join(to).map_err(|_| {
                    format!("the site sent it on to `{to}`, which is not an address")
                })?;
                url = check_address(next.as_str(), links)?;
                continue;
            }
            Ok(response) => response,
            Err(ureq::Error::Status(code, _)) => {
                return Err(format!("the site answered {code}, not the file"));
            }
            Err(ureq::Error::Transport(e)) => {
                let said = e.to_string();
                return Err(if said.contains(OWN_NETWORK) {
                    OWN_NETWORK.into()
                } else if said.contains("timed out") || said.contains("Timeout") {
                    format!("the site did not answer within {FETCH_SECONDS} seconds")
                } else {
                    format!("the site could not be reached: {}", e.kind())
                });
            }
        };
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(MAX_SOUND as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "the site stopped sending the file part way".to_string())?;
        if bytes.len() > MAX_SOUND {
            return Err(format!(
                "that is more than {} MB, as much as a file can be",
                MAX_SOUND / 1024 / 1024
            ));
        }
        return Ok(bytes);
    }
    Err(format!("the site sent it on more than {REDIRECTS} times"))
}

/// An address as its owner is shown it, with nothing after `?` or `#`,
/// which may hold a key to the file.
pub fn shown(url: &str) -> String {
    match Url::parse(url) {
        Ok(mut u) => {
            u.set_query(None);
            u.set_fragment(None);
            u.to_string()
        }
        Err(_) => url.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_opened_is_https_with_a_site_and_nothing_secret() {
        assert_eq!(
            opened_link(" https://calendar.example.org/our-group?week=2 ").unwrap(),
            "https://calendar.example.org/our-group?week=2"
        );
        for refused in [
            "",
            "http://calendar.example.org/",
            "javascript:alert(1)",
            "data:text/html,hi",
            "https://ann:secret@calendar.example.org/",
            "https://calendar.example.org/next week",
            "calendar.example.org",
        ] {
            assert!(opened_link(refused).is_err(), "{refused}");
        }
        let longest = format!("https://example.org/{}", "a".repeat(MAX_LINK - 20));
        assert_eq!(longest.len(), MAX_LINK);
        assert!(opened_link(&longest).is_ok());
        assert!(opened_link(&format!("{longest}a")).is_err());
    }

    #[test]
    fn the_servers_own_network_is_not_public() {
        for own in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "::1",
            "::",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "64:ff9b::a9fe:a9fe",
            "2002:7f00:1::",
            "::7f00:1",
        ] {
            let ip: IpAddr = own.parse().unwrap_or_else(|e| panic!("{own}: {e}"));
            assert!(!is_public(ip), "{own}");
        }
        for public in ["93.184.216.34", "1.1.1.1", "2606:4700::1111"] {
            let ip: IpAddr = public.parse().unwrap_or_else(|e| panic!("{public}: {e}"));
            assert!(is_public(ip), "{public}");
        }
    }

    #[test]
    fn only_addresses_a_link_may_name_are_taken() {
        let anywhere = Links::Anywhere;
        assert!(check_address("https://example.org/map.png", &anywhere).is_ok());
        for bad in [
            "file:///etc/passwd",
            "ftp://example.org/x",
            "https://user:pw@example.org/x",
            "not an address",
        ] {
            assert!(check_address(bad, &anywhere).is_err(), "{bad}");
        }
        let hosts = Links::Hosts(vec!["example.org".into()]);
        assert!(check_address("https://cdn.example.org/x.png", &hosts).is_ok());
        assert!(check_address("https://example.org.evil.test/x.png", &hosts).is_err());
        assert!(check_address("https://example.org/x.png", &Links::Off).is_err());
        // The page's tests' one host, and no other, on the server's network
        let own = Links::OwnHost("host.docker.internal".into());
        assert!(check_address("http://host.docker.internal:9/x.png", &own).is_ok());
        for other in [
            "http://127.0.0.1/x.png",
            "http://169.254.169.254/latest/meta-data",
            "http://localhost/x.png",
            "http://cdn.host.docker.internal/x.png",
        ] {
            assert!(check_address(other, &own).is_err(), "{other}");
        }
    }

    #[test]
    fn a_link_to_the_servers_own_network_is_refused_before_it_is_asked() {
        for own in [
            "http://127.0.0.1:1/x.png",
            "http://localhost:1/x.png",
            "http://169.254.169.254/latest/meta-data/",
            "http://[::1]:1/x.png",
        ] {
            assert_eq!(
                fetch(own, &Links::Anywhere),
                Err(OWN_NETWORK.into()),
                "{own}"
            );
        }
    }

    #[test]
    fn what_an_owner_is_shown_leaves_out_a_key() {
        assert_eq!(
            shown("https://example.org/map.png?token=secret#x"),
            "https://example.org/map.png"
        );
    }
}
