use std::process::Command;

#[test]
fn version_matches_package() {
    let output = Command::new(env!("CARGO_BIN_EXE_tenon"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        format!("tenon {}\n", env!("CARGO_PKG_VERSION")).as_bytes()
    );
    assert!(output.stderr.is_empty());
}
