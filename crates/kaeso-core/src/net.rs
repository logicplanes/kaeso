use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        // RFC 8215's local-use NAT64 prefix may embed the IPv4 address at any RFC 6052 prefix
        // length, so no single reading of its bits says where it leads.
        IpAddr::V6(v6) if local_nat64(v6).is_some() => false,
        IpAddr::V6(v6) => match embedded_v4(v6) {
            Some(v4) => is_public_v4(v4),
            None => is_public_v6(v6),
        },
    }
}

// https://learn.microsoft.com/azure/virtual-network/what-is-ip-address-168-63-129-16
const AZURE_WIRE_SERVER: Ipv4Addr = Ipv4Addr::new(168, 63, 129, 16);

// https://www.alibabacloud.com/help/en/ecs/user-guide/view-instance-metadata
const ALIBABA_METADATA: Ipv4Addr = Ipv4Addr::new(100, 100, 100, 200);

fn is_metadata_v4(ip: Ipv4Addr) -> bool {
    ip.is_link_local() || ip == AZURE_WIRE_SERVER || ip == ALIBABA_METADATA
}

pub fn is_link_local_or_metadata(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_metadata_v4(v4),
        IpAddr::V6(v6) => match (local_nat64(v6), embedded_v4(v6)) {
            (Some(layouts), _) => layouts.into_iter().any(is_metadata_v4),
            (None, Some(v4)) => is_metadata_v4(v4),
            (None, None) => {
                let s = v6.segments();
                (s[0] & 0xffc0) == 0xfe80
                    || s == [0xfd00, 0x0ec2, 0, 0, 0, 0, 0, 0x0254]
                    || teredo_client(v6).is_some_and(is_metadata_v4)
            }
        },
    }
}

fn embedded_v4(ip: Ipv6Addr) -> Option<Ipv4Addr> {
    let s = ip.segments();
    let low = Ipv4Addr::from(u32::from(s[6]) << 16 | u32::from(s[7]));
    match s {
        [0, 0, 0, 0, 0, 0xffff, _, _] => Some(low),
        // IPv4-translated (RFC 2765 section 2.1, obsoleted by RFC 6145): a translator configured
        // with this prefix maps it to the IPv4 address in the last 32 bits.
        [0, 0, 0, 0, 0xffff, 0, _, _] => Some(low),
        [0, 0, 0, 0, 0, 0, _, _] if !ip.is_loopback() && !ip.is_unspecified() => Some(low),
        [0x64, 0xff9b, 0, 0, 0, 0, _, _] => Some(low),
        [0x2002, high, low16, ..] => Some(Ipv4Addr::from(u32::from(high) << 16 | u32::from(low16))),
        _ => None,
    }
}

// RFC 6052 section 2.2: inside 64:ff9b:1::/48 (RFC 8215) the IPv4 address sits at the /48,
// /56, /64 or /96 layout, skipping bits 64 to 71.
fn local_nat64(ip: Ipv6Addr) -> Option<[Ipv4Addr; 4]> {
    let b = ip.octets();
    ip.segments().starts_with(&[0x64, 0xff9b, 1]).then(|| {
        [
            Ipv4Addr::new(b[6], b[7], b[9], b[10]),
            Ipv4Addr::new(b[7], b[9], b[10], b[11]),
            Ipv4Addr::new(b[9], b[10], b[11], b[12]),
            Ipv4Addr::new(b[12], b[13], b[14], b[15]),
        ]
    })
}

// RFC 4380 section 4: a Teredo address carries its client's IPv4 address inverted in the last 32 bits.
fn teredo_client(ip: Ipv6Addr) -> Option<Ipv4Addr> {
    let s = ip.segments();
    (s[0] == 0x2001 && s[1] == 0)
        .then(|| Ipv4Addr::from(!(u32::from(s[6]) << 16 | u32::from(s[7]))))
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || is_metadata_v4(ip)
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        || a == 0
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b == 18 || b == 19))
        || a >= 240)
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let [first, second, third, ..] = ip.segments();
    // Only 2000::/3 is allocated for global unicast (IANA IPv6 Address Space registry); the forms
    // outside it that carry an IPv4 address were unwrapped before. Inside it, the blocks the IANA
    // special-purpose registry marks not globally reachable stay refused: documentation, Teredo,
    // benchmarking and the deprecated ORCHID.
    (first & 0xe000) == 0x2000
        && !(first == 0x2001
            && (second == 0x0db8
                || second == 0
                || (second == 2 && third == 0)
                || (second & 0xfff0) == 0x0010))
        && !(first == 0x3fff && (second & 0xf000) == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_local_and_cloud_metadata_addresses_are_known() {
        for ip in [
            "169.254.169.254",
            "168.63.129.16",
            "169.254.0.1",
            "fe80::1",
            "fd00:ec2::254",
            "::ffff:169.254.169.254",
            "::ffff:168.63.129.16",
            "100.100.100.200",
            "::ffff:100.100.100.200",
            "::ffff:0:a9fe:a9fe",
            "2001:0:4136:e378:8000:63bf:5601:5601",
            "64:ff9b:1:a9fe:a9:fe00::",
            "64:ff9b:1:0:a9:fea9:fe00:0",
            "64:ff9b:1:a9:fe:a9fe::",
            "64:ff9b:1::a9fe:a9fe",
        ] {
            assert!(is_link_local_or_metadata(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "10.0.0.1",
            "127.0.0.1",
            "192.168.1.1",
            "fd00::1",
            "1.1.1.1",
            "168.63.129.17",
            "100.100.100.201",
            "::1",
        ] {
            assert!(!is_link_local_or_metadata(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn private_and_special_addresses_are_not_public() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "168.63.129.16",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
            "192.0.2.1",
            "198.18.0.1",
            "::1",
            "::",
            "fc00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "2001:db8::1",
            "64:ff9b::a9fe:a9fe",
            "64:ff9b:1::a00:1",
            "::7f00:1",
            "2002:a9fe:a9fe::1",
            "2001::1",
            "fec0::1",
            "100::1",
            "3fff::1",
            "2001:2::1",
            "2001:10::1",
            "::ffff:0:7f00:1",
            "::ffff:0:a00:1",
            "::ffff:0:c0a8:101",
            "::ffff:1:7f00:1",
            "64:ff9b::1:7f00:1",
            "64:ff9b:1:a00:0:100:808:808",
            "64:ff9b:1::808:808",
            "4000::1",
            "1::1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "8.8.8.8",
            "1.1.1.1",
            "168.63.129.17",
            "2606:4700:4700::1111",
            "::ffff:8.8.8.8",
            "64:ff9b::808:808",
            "2002:808:808::1",
            "::ffff:0:808:808",
            "2001:1::1",
            "2001:3::1",
            "2001:4:112::1",
            "2001:20::1",
            "2001:30::1",
            "2620:4f:8000::1",
        ] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
    }

    use proptest::prelude::*;

    fn halves(v4: Ipv4Addr) -> [u16; 2] {
        let [a, b, c, d] = v4.octets();
        [u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d])]
    }

    // Every IPv6 form Kaeso knows to carry an IPv4 address on to it, for any IPv4 address.
    fn carriers(v4: Ipv4Addr, rest: [u16; 5]) -> Vec<Ipv6Addr> {
        let [a, b] = halves(v4);
        vec![
            v4.to_ipv6_mapped(),
            Ipv6Addr::new(0, 0, 0, 0, 0xffff, 0, a, b),
            Ipv6Addr::new(0x64, 0xff9b, 0, 0, 0, 0, a, b),
            Ipv6Addr::new(0x2002, a, b, rest[0], rest[1], rest[2], rest[3], rest[4]),
        ]
    }

    fn special_v4() -> impl Strategy<Value = Ipv4Addr> {
        let block = prop::sample::select(vec![
            (Ipv4Addr::new(0, 0, 0, 0), 8),
            (Ipv4Addr::new(10, 0, 0, 0), 8),
            (Ipv4Addr::new(100, 64, 0, 0), 10),
            (Ipv4Addr::new(127, 0, 0, 0), 8),
            (Ipv4Addr::new(169, 254, 0, 0), 16),
            (Ipv4Addr::new(172, 16, 0, 0), 12),
            (Ipv4Addr::new(192, 0, 0, 0), 24),
            (Ipv4Addr::new(192, 0, 2, 0), 24),
            (Ipv4Addr::new(192, 168, 0, 0), 16),
            (Ipv4Addr::new(198, 18, 0, 0), 15),
            (Ipv4Addr::new(198, 51, 100, 0), 24),
            (Ipv4Addr::new(203, 0, 113, 0), 24),
            (Ipv4Addr::new(224, 0, 0, 0), 4),
            (Ipv4Addr::new(240, 0, 0, 0), 4),
            (AZURE_WIRE_SERVER, 32),
            (ALIBABA_METADATA, 32),
        ]);
        (block, any::<u32>()).prop_map(|((base, len), bits)| {
            let host = u32::MAX.checked_shr(len).unwrap_or(0);
            Ipv4Addr::from(u32::from(base) | (bits & host))
        })
    }

    proptest! {
        #[test]
        fn an_ipv4_address_carried_in_ipv6_is_judged_as_the_ipv4_address(
            v4 in any::<u32>().prop_map(Ipv4Addr::from),
            rest in any::<[u16; 5]>(),
        ) {
            for v6 in carriers(v4, rest) {
                prop_assert_eq!(is_public(IpAddr::V6(v6)), is_public(IpAddr::V4(v4)), "{}", v6);
                prop_assert_eq!(
                    is_link_local_or_metadata(IpAddr::V6(v6)),
                    is_link_local_or_metadata(IpAddr::V4(v4)),
                    "{}",
                    v6
                );
            }
        }

        #[test]
        fn no_private_or_special_ipv4_address_is_public_in_any_form(
            v4 in special_v4(),
            rest in any::<[u16; 5]>(),
        ) {
            prop_assert!(!is_public(IpAddr::V4(v4)), "{}", v4);
            for v6 in carriers(v4, rest) {
                prop_assert!(!is_public(IpAddr::V6(v6)), "{}", v6);
            }
            let [a, b] = halves(v4);
            let compatible = Ipv6Addr::new(0, 0, 0, 0, 0, 0, a, b);
            prop_assert!(!is_public(IpAddr::V6(compatible)), "{}", compatible);
            let teredo = Ipv6Addr::new(0x2001, 0, rest[0], rest[1], rest[2], rest[3], !a, !b);
            prop_assert!(!is_public(IpAddr::V6(teredo)), "{}", teredo);
        }

        #[test]
        fn nothing_outside_global_unicast_or_inside_local_nat64_is_public(bits in any::<u128>()) {
            let v6 = Ipv6Addr::from(bits);
            let s = v6.segments();
            let carries_v4 = (s[..5] == [0; 5] && (s[5] == 0 || s[5] == 0xffff))
                || s[..6] == [0, 0, 0, 0, 0xffff, 0]
                || s[..6] == [0x64, 0xff9b, 0, 0, 0, 0];
            if (s[0] & 0xe000) != 0x2000 && !carries_v4 {
                prop_assert!(!is_public(IpAddr::V6(v6)), "{}", v6);
            }
            let local = Ipv6Addr::from(bits & !(u128::MAX << 80) | (0x0064_ff9b_0001_u128 << 80));
            prop_assert!(!is_public(IpAddr::V6(local)), "{}", local);
        }
    }
}
