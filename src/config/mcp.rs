use std::net::IpAddr;
use std::str::FromStr;

use laravel::config::Section;

/// The MCP server, which can be turned off without another deploy of the code.
#[derive(Clone, Section)]
pub struct Mcp {
    #[env("MCP_ENABLED", default = true)]
    pub enabled: bool,

    /// Where the requests of many people come from, such as the connectors of Claude:
    /// https://platform.claude.com/docs/en/api/ip-addresses
    #[env("MCP_SHARED_NETWORKS", default = Networks::of_claude())]
    pub shared_networks: Networks,

    /// Where it also answers, besides `APP_URL`: the previous address, so that no connector breaks.
    #[env("MCP_OTHER_HOSTS", default = Hosts::default())]
    pub other_hosts: Hosts,
}

/// Names separated by commas, such as `old.example.com`, without `https://`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hosts(Vec<String>);

impl Hosts {
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

impl FromStr for Hosts {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.trim().is_empty() {
            return Ok(Self::default());
        }
        let hosts: Vec<_> = text.split(',').map(|host| host.trim().to_ascii_lowercase()).collect();
        let is_part =
            |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        let is_host = |host: &String| host.split('.').all(is_part);

        if hosts.iter().all(is_host) {
            Ok(Self(hosts))
        } else {
            Err("use names separated by commas, such as old.example.com, without https://")
        }
    }
}

/// Networks separated by commas, such as `192.0.2.0/24,2001:db8::/32`. None when it is empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Networks(Vec<Network>);

/// The first address of a network, as a number, and how many bits its addresses have in common.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Network {
    first: IpAddr,
    prefix: u32,
}

impl Networks {
    fn of_claude() -> Self {
        "160.79.104.0/21,153.61.216.0/21"
            .parse()
            .expect("the default networks are valid")
    }

    pub fn contain(&self, address: IpAddr) -> bool {
        self.0.iter().any(|network| network.contains(address))
    }
}

impl Network {
    fn contains(self, address: IpAddr) -> bool {
        self.first.is_ipv4() == address.is_ipv4() && first_of(address, self.prefix) == self.first
    }
}

/// The first address of the network of an address.
fn first_of(address: IpAddr, prefix: u32) -> IpAddr {
    match address {
        IpAddr::V4(address) => IpAddr::V4((address.to_bits() & u32::MAX.unbounded_shl(32 - prefix)).into()),
        IpAddr::V6(address) => IpAddr::V6((address.to_bits() & u128::MAX.unbounded_shl(128 - prefix)).into()),
    }
}

impl FromStr for Networks {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.trim().is_empty() {
            return Ok(Self(Vec::new()));
        }

        text.split(',')
            .map(|network| read_network(network.trim()))
            .collect::<Option<_>>()
            .map(Self)
            .ok_or("use networks separated by commas, such as 192.0.2.0/24, each with its first address")
    }
}

fn read_network(text: &str) -> Option<Network> {
    let (first, prefix) = text.split_once('/')?;
    let (first, prefix): (IpAddr, u32) = (first.parse().ok()?, prefix.parse().ok()?);
    let bits = if first.is_ipv4() { 32 } else { 128 };
    // The whole Internet would be a single visitor...
    let is_valid = (1..=bits).contains(&prefix) && first_of(first, prefix) == first;

    is_valid.then_some(Network { first, prefix })
}

#[cfg(test)]
mod tests {
    use laravel::config::Env;

    use super::*;

    fn networks(text: &str) -> Networks {
        text.parse().unwrap()
    }

    #[test]
    fn the_default_networks_are_the_ones_of_claude() {
        let mcp = Mcp::from_env(&Env::from_iter([("APP_NAME", "x")]));

        for (address, is_shared) in [
            ("160.79.103.255", false),
            ("160.79.104.0", true),
            ("160.79.111.255", true),
            ("160.79.112.0", false),
            ("153.61.215.255", false),
            ("153.61.216.0", true),
            ("153.61.223.255", true),
            ("153.61.224.0", false),
            ("::ffff:a04f:6800", false), // the framework already turned it into an IPv4
        ] {
            assert_eq!(
                mcp.shared_networks.contain(address.parse().unwrap()),
                is_shared,
                "{address}"
            );
        }
    }

    #[test]
    fn networks_have_any_size() {
        for (network, inside, outside) in [
            ("192.0.2.7/32", "192.0.2.7", "192.0.2.8"),
            ("128.0.0.0/1", "255.0.0.1", "127.0.0.1"),
            (" 2001:db8::/32 , 192.0.2.0/24", "2001:db8:ffff::1", "2001:db9::1"),
        ] {
            assert!(networks(network).contain(inside.parse().unwrap()), "{network}");
            assert!(!networks(network).contain(outside.parse().unwrap()), "{network}");
        }
        assert!(!networks("").contain("192.0.2.1".parse().unwrap()));
    }

    #[test]
    fn other_hosts_are_only_names() {
        let hosts: Hosts = " Old.example.com , other.example".parse().unwrap();
        assert!(hosts.iter().eq(["old.example.com", "other.example"]));
        assert_eq!("".parse(), Ok(Hosts::default()));

        for text in [
            "https://old.example.com",
            "*",
            "*.example.com",
            "a.example,",
            "a.example/mcp",
        ] {
            let env = Env::from_iter([("MCP_OTHER_HOSTS", text)]);
            Mcp::from_env(&env);

            assert!(env.validate().is_err(), "{text}");
        }
    }

    #[test]
    fn anything_else_stops_the_start() {
        for text in [
            "160.79.104.0",
            "160.79.104.1/21",
            "160.79.104.0/33",
            "0.0.0.0/0",
            "160.79.104.0/21,",
            "2001:db8::/129",
            "claude",
        ] {
            let env = Env::from_iter([("MCP_SHARED_NETWORKS", text)]);
            Mcp::from_env(&env);

            assert!(env.validate().is_err(), "{text}");
        }
    }
}
