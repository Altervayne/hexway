//! A web address taken apart into what a request needs. Only the plain shape
//! Hexway's own addresses have is taken: a scheme, a host, a port if any, and
//! a path, in printable ASCII with no user name.

const HTTPS_PORT: u16 = 443;
const HTTP_PORT: u16 = 80;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Address {
    pub(super) secure: bool,
    pub(super) host: String,
    pub(super) port: u16,
    /// Begins with a slash.
    pub(super) path: String,
}

impl Address {
    /// `address` taken apart; an `http://` one only when `plain_http` allows it.
    pub(super) fn parse(address: &str, plain_http: bool) -> Option<Address> {
        if !address.bytes().all(|byte| byte.is_ascii_graphic()) || address.contains(['@', '\\', '#']) {
            return None;
        }
        let (secure, rest) = match address.strip_prefix("https://") {
            Some(rest) => (true, rest),
            None => (false, address.strip_prefix("http://").filter(|_| plain_http)?),
        };
        let (place, path) = rest.split_once('/')?;
        let (host, port) = match place.split_once(':') {
            Some((host, port)) => (host, port.parse().ok().filter(|port| *port != 0)?),
            None => (place, if secure { HTTPS_PORT } else { HTTP_PORT }),
        };
        if host.is_empty() || !host.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-')) {
            return None;
        }
        Some(Address { secure, host: host.to_owned(), port, path: format!("/{path}") })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Address;

    #[test]
    fn an_address_is_taken_apart() {
        let expected = |secure, host: &str, port, path: &str| {
            Some(Address { secure, host: host.to_owned(), port, path: path.to_owned() })
        };
        assert_eq!(
            Address::parse("https://github.com/a/b/releases/latest/download/update.txt", false),
            expected(true, "github.com", 443, "/a/b/releases/latest/download/update.txt")
        );
        assert_eq!(Address::parse("https://host:8443/", false), expected(true, "host", 8443, "/"));
        assert_eq!(Address::parse("http://10.0.0.2:8000/u", true), expected(false, "10.0.0.2", 8000, "/u"));
        assert_eq!(Address::parse("http://host/u", true), expected(false, "host", 80, "/u"));
    }

    #[test]
    fn plain_http_needs_leave_and_any_other_shape_is_refused() {
        assert_eq!(Address::parse("http://host/u", false), None);
        for bad in [
            "", "host/u", "ftp://host/u", "file:///c:/u", "https://", "https:///u", "https://host", "https://host:/u",
            "https://host:0/u", "https://host:65536/u", "https://me@host/u", "https://host/a b", "https://host/\u{E9}",
            "https://host\\x/u", "https://host/u\r\nX: y", "HTTPS://host/u", "https://h_st/u", "https://host/u#part",
        ] {
            assert_eq!(Address::parse(bad, true), None, "{bad:?}");
        }
    }
}
