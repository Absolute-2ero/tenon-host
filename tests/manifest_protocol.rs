use tenon_host::{
    manifest::{PackageManifest, UnsupportedProtocol},
    version::ProtocolVersion,
};

const PACKAGE: &str = concat!(
    include_str!("fixtures/minimal/package.toml"),
    r#"
[[modules]]
id = "client"
version = "1.0.0"
protocol = "1.1"
command = ["./client"]

[[modules.requires]]
service = "other.logging"
version = "2.0"

[[modules]]
id = "next"
version = "1.0.0"
protocol = "2.0"
command = ["./next"]
"#
);

fn protocol(s: &str) -> ProtocolVersion {
    s.parse().unwrap()
}

#[test]
fn a_gap_in_the_supported_set_is_not_implicit_compatibility() {
    let pkg: PackageManifest = PACKAGE.parse().unwrap();
    let supported = ["1.0", "1.3", "2.0"].map(protocol);
    let error = pkg.check_protocols(&supported).unwrap_err();
    assert_eq!(
        error,
        UnsupportedProtocol {
            index: 1,
            module: "demo.minimal.client".parse().unwrap(),
            protocol: protocol("1.1"),
        }
    );
    assert!(error.to_string().contains("modules[1].protocol"));
    // 换宿主不用重新解析；即使包外依赖缺席，也可独立验证协议。
    assert_eq!(
        pkg.check_protocols(&["2.0", "1.1", "1.0"].map(protocol)),
        Ok(())
    );
    assert_eq!(pkg.check_protocols(&supported), Err(error));
}

#[test]
fn preflight_checks_every_module_in_declaration_order() {
    let pkg: PackageManifest = PACKAGE.parse().unwrap();
    for (index, module) in pkg.modules().iter().enumerate() {
        let versions: Vec<_> = pkg.modules()[..index].iter().map(|m| m.protocol).collect();
        let error = pkg.check_protocols(&versions).unwrap_err();
        assert_eq!(error.index, index);
        assert_eq!(error.module, module.id);
        assert_eq!(error.protocol, module.protocol);
    }
}

#[test]
fn valid_extreme_versions_are_neither_reserved_nor_automatically_supported() {
    let minimal = include_str!("fixtures/minimal/package.toml");
    for declared in ["0.0", "4294967295.4294967295"] {
        let pkg: PackageManifest = minimal
            .replace("protocol = \"1.0\"", &format!("protocol = '{declared}'"))
            .parse()
            .unwrap();
        assert!(pkg.check_protocols(&[protocol("1.0")]).is_err());
        assert!(pkg.check_protocols(&[protocol(declared)]).is_ok());
    }
}
