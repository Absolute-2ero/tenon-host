use std::{cmp::Ordering, error::Error};
use tenon_host::version::{
    OfferError, OfferedVersions, ParsePairError, ProtocolVersion, ServiceVersion, SoftwareVersion,
};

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
fn offer_requires_at_least_one_version() {
    assert_eq!(OfferedVersions::new([]), Err(OfferError::Empty));
}

#[test]
fn offer_rejects_repeated_majors_instead_of_merging_them() {
    for versions in [
        ["1.2", "2.0", "1.2"],
        ["1.2", "2.0", "1.3"],
        ["1.3", "2.0", "1.2"],
    ] {
        let parsed = versions.map(|s| s.parse().unwrap());
        assert_eq!(
            OfferedVersions::new(parsed),
            Err(OfferError::DuplicateMajor(1)),
            "{versions:?}"
        );
    }
}

#[test]
fn offer_returns_the_declared_version_only_within_the_requested_major() {
    let v1 = "1.2".parse().unwrap();
    let v2 = "2.0".parse().unwrap();
    let offered = OfferedVersions::new([v2, v1]).unwrap();
    assert_eq!(offered, OfferedVersions::new([v1, v2]).unwrap());
    for (required, expected) in [
        ("1.1", Some(v1)),
        ("1.2", Some(v1)),
        ("1.3", None),
        ("2.0", Some(v2)),
        ("2.1", None),
        ("3.0", None),
    ] {
        assert_eq!(
            offered.matching(&required.parse().unwrap()),
            expected,
            "{required}"
        );
    }
}

#[test]
fn offers_are_independent_even_at_the_major_boundaries() {
    let zero = ServiceVersion { major: 0, minor: 0 };
    let max = ServiceVersion {
        major: u32::MAX,
        minor: u32::MAX,
    };
    let first = OfferedVersions::new([zero, max]).unwrap();
    let second = OfferedVersions::new([zero]).unwrap();
    assert_eq!(first.matching(&zero), Some(zero));
    assert_eq!(second.matching(&zero), Some(zero));
    assert_eq!(first.matching(&max), Some(max));
    assert_eq!(second.matching(&max), None);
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
