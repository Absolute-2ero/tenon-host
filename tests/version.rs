use std::{cmp::Ordering, error::Error};
use tenon_host::version::{ParsePairError, ProtocolVersion, ServiceVersion, SoftwareVersion};

#[test]
fn software_version_requires_a_complete_identifier_not_a_range() {
    for text in [
        "", "1", "1.2", "^1.2.3", "v1.2.3", "01.2.3", "1.2.3-01", "1.2.3+", "1.2.3 ",
    ] {
        let err = text.parse::<SoftwareVersion>().unwrap_err();
        assert!(err.source().is_some(), "{text:?}");
    }
    let text = "1.2.3-rc.1+linux.007";
    let version = text.parse::<SoftwareVersion>().unwrap();
    assert_eq!(version.to_string(), text);
    assert_eq!(
        version.to_string().parse::<SoftwareVersion>().unwrap(),
        version
    );
}

#[test]
fn software_components_are_u64_not_u32() {
    let max = format!("0.{}.0", u64::MAX);
    assert_eq!(max.parse::<SoftwareVersion>().unwrap().to_string(), max);
    assert!(
        "0.18446744073709551616.0"
            .parse::<SoftwareVersion>()
            .is_err()
    );
}

#[test]
fn build_metadata_distinguishes_versions_but_does_not_change_precedence() {
    let linux: SoftwareVersion = "1.0.0+linux".parse().unwrap();
    let windows: SoftwareVersion = "1.0.0+windows".parse().unwrap();
    let plain: SoftwareVersion = "1.0.0".parse().unwrap();
    assert_ne!(linux, windows);
    assert_ne!(linux, plain);
    assert_eq!(linux.cmp_precedence(&windows), Ordering::Equal);
    assert_eq!(linux.cmp_precedence(&plain), Ordering::Equal);
}

#[test]
fn semver_precedence_orders_prereleases_and_numeric_components() {
    let versions = [
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
        "1.0.1",
        "1.1.0",
        "2.0.0",
    ]
    .map(|s| s.parse::<SoftwareVersion>().unwrap());
    for (a, b) in versions.iter().zip(versions.iter().skip(1)) {
        assert_eq!(a.cmp_precedence(b), Ordering::Less, "{a} vs {b}");
    }
}

#[test]
fn service_and_protocol_round_trip_both_u32_boundaries() {
    for (major, minor) in [
        (0, 0),
        (0, 1),
        (0, u32::MAX),
        (u32::MAX, 0),
        (u32::MAX, u32::MAX),
    ] {
        let text = format!("{major}.{minor}");
        let service = text.parse::<ServiceVersion>().unwrap();
        let protocol = text.parse::<ProtocolVersion>().unwrap();
        assert_eq!(service, ServiceVersion { major, minor });
        assert_eq!(protocol, ProtocolVersion { major, minor });
        assert_eq!(service.to_string(), text);
        assert_eq!(protocol.to_string(), text);
    }
}

#[test]
fn both_pair_types_reject_noncanonical_or_out_of_range_input() {
    for text in [
        "",
        ".",
        "1",
        ".1",
        "1.",
        "1..0",
        "1.0.0",
        "01.2",
        "1.02",
        "00.0",
        "1.00",
        "+1.0",
        "1.+2",
        "-1.0",
        "1.-2",
        "v1.0",
        "1.0-alpha",
        "1.0+build",
        " 1.0",
        "1.0 ",
        "1.0\n",
        "１.0",
        "1.０",
        "1。0",
        "4294967296.0",
        "0.4294967296",
    ] {
        assert_eq!(
            text.parse::<ServiceVersion>(),
            Err(ParsePairError),
            "{text:?}"
        );
        assert_eq!(
            text.parse::<ProtocolVersion>(),
            Err(ParsePairError),
            "{text:?}"
        );
    }
}

#[test]
fn provider_must_match_the_major_and_meet_the_minimum_minor() {
    for (provided, required, matches) in [
        ("1.1", "1.1", true),
        ("1.3", "1.1", true),
        ("1.1", "1.3", false),
        ("2.0", "1.0", false),
        ("1.9", "2.0", false),
        ("0.2", "0.1", true),
        ("1.10", "1.9", true),
    ] {
        let provider = provided.parse::<ServiceVersion>().unwrap();
        let requirement = required.parse::<ServiceVersion>().unwrap();
        assert_eq!(
            provider.satisfies(&requirement),
            matches,
            "{provided} vs {required}"
        );
    }
}

#[test]
fn protocol_support_is_explicit_even_within_a_major_version() {
    let supported: [ProtocolVersion; 3] = ["1.0", "1.3", "2.0"].map(|s| s.parse().unwrap());
    for (declared, expected) in [
        ("1.0", true),
        ("1.1", false),
        ("1.3", true),
        ("1.4", false),
        ("2.0", true),
    ] {
        assert_eq!(
            supported.contains(&declared.parse().unwrap()),
            expected,
            "{declared}"
        );
    }
}
