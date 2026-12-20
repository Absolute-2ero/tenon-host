use std::{
    fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt, symlink},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use tenon_host::manifest::{LoadError, MAX_MANIFEST_BYTES, ManifestError, PackageManifest};

const MINIMAL: &str = include_str!("fixtures/minimal/package.toml");

// 不依赖外部安装目录，且并行执行时各用一个私有目录。
fn with_package(test: impl FnOnce(&Path)) {
    let parent = std::env::temp_dir().canonicalize().unwrap();
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = parent.join(format!("tenon-manifest-{}-{nonce}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    test(&root);
    assert_eq!(root.canonicalize().unwrap(), root);
    assert_eq!(root.parent(), Some(parent.as_path()));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn reading_and_preflight_leave_the_program_unexecuted() {
    with_package(|root| {
        let program = root.join("worker");
        fs::write(&program, "#!/bin/sh\n: > \"${0%/*}/started\"\n").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(root.join("package.toml"), MINIMAL).unwrap();
        let package = PackageManifest::read_from(root).unwrap();
        assert!(package.check_protocols(&[]).is_err());
        package.check_protocols(&["1.0".parse().unwrap()]).unwrap();
        assert!(!root.join("started").try_exists().unwrap());
    });
}

#[test]
fn rejects_links_and_directories_even_when_the_link_target_is_valid() {
    with_package(|root| {
        fs::write(root.join("other"), MINIMAL).unwrap();
        symlink("other", root.join("package.toml")).unwrap();
        assert!(matches!(
            PackageManifest::read_from(root),
            Err(LoadError::NotRegularFile)
        ));
    });
    with_package(|root| {
        fs::create_dir(root.join("package.toml")).unwrap();
        assert!(matches!(
            PackageManifest::read_from(root),
            Err(LoadError::NotRegularFile)
        ));
    });
}

#[test]
fn file_limit_counts_bytes_and_a_repaired_file_can_be_read_again() {
    with_package(|root| {
        let file = root.join("package.toml");
        let mut data = format!("{MINIMAL}#测").into_bytes();
        data.resize(MAX_MANIFEST_BYTES, b'a');
        fs::write(&file, &data).unwrap();
        PackageManifest::read_from(root).unwrap();
        data.push(b'b');
        fs::write(&file, &data).unwrap();
        assert!(matches!(
            PackageManifest::read_from(root),
            Err(LoadError::TooLarge)
        ));
        fs::write(&file, [b'#', 0xff]).unwrap();
        assert!(matches!(
            PackageManifest::read_from(root),
            Err(LoadError::InvalidUtf8 { offset: 1 })
        ));
        fs::write(&file, MINIMAL).unwrap();
        assert_eq!(
            PackageManifest::read_from(root).unwrap(),
            MINIMAL.parse().unwrap()
        );
    });
}

#[test]
fn syntax_positions_count_characters_and_do_not_include_document_text() {
    let text = "# 示例\r\n'键' = ?DO_NOT_ECHO";
    let err = text.parse::<PackageManifest>().unwrap_err();
    assert!(
        matches!(
            err,
            LoadError::Syntax {
                location: Some((2, 7))
            }
        ),
        "{err}"
    );
    assert!(!format!("{err} {err:?}").contains("DO_NOT_ECHO"));
}

#[test]
fn field_diagnostics_keep_the_nested_path_and_specific_reason() {
    for (suffix, expected, detail) in [
        (
            "provides.'demo.calc'=[]",
            "modules[0].provides.\"demo.calc\"",
            "至少一个版本",
        ),
        (
            "provides.'demo.calc'=['7.1','7.0']",
            "modules[0].provides.\"demo.calc\"",
            "主版本 7",
        ),
        (
            "provides.'demo.calc'=['1.0','02.0']",
            "modules[0].provides.\"demo.calc\"[1]",
            "MAJOR.MINOR",
        ),
        (
            "[[modules.requires]]\nservice='demo'\nversion='1.0'",
            "modules[0].requires[0].service",
            "2 段",
        ),
    ] {
        let err = format!("{MINIMAL}{suffix}")
            .parse::<PackageManifest>()
            .unwrap_err();
        let LoadError::Field { path, reason } = err else {
            panic!("{err}")
        };
        assert_eq!(path, expected);
        assert!(reason.contains(detail), "{reason}");
    }
}

#[test]
fn command_diagnostic_names_the_argument_without_printing_it() {
    let text = MINIMAL.replace("\"./worker\"", r#""./worker", "DO_NOT_ECHO\u0000""#);
    let err = text.parse::<PackageManifest>().unwrap_err();
    assert!(
        matches!(&err, LoadError::Invalid { path, source: ManifestError::NulInCommand { index: 1 } } if path == "modules[0].command[1]")
    );
    assert!(!format!("{err} {err:?}").contains("DO_NOT_ECHO"));
}
