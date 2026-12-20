use tenon_host::identity::{ModuleId, Namespace, PackageId, ParseIdError, ServiceId};

#[test]
fn identity_kinds_require_exact_segment_counts() {
    for (text, count) in [("a", 1), ("a.b", 2), ("a.b.c", 3), ("a.b.c.d", 4)] {
        assert_eq!(text.parse::<Namespace>().is_ok(), count == 1);
        assert_eq!(text.parse::<PackageId>().is_ok(), count == 2);
        assert_eq!(text.parse::<ModuleId>().is_ok(), count == 3);
        assert_eq!(text.parse::<ServiceId>().is_ok(), count == 2);
    }
    assert_eq!(
        "demo.main".parse::<ModuleId>(),
        Err(ParseIdError::WrongSegmentCount {
            expected: 3,
            actual: 2,
        })
    );
}

#[test]
fn same_text_can_name_a_package_and_a_service() {
    let text = "demo.calculator";
    let package: PackageId = text.parse().unwrap();
    let service: ServiceId = text.parse().unwrap();
    assert_eq!(package.as_str(), service.as_str());
    assert_eq!(package.to_string(), text);
    assert_eq!(service.to_string(), text);
}

#[test]
fn parsed_id_outlives_its_source_and_preserves_spelling() {
    let id = {
        let input = String::from("demo_2.calc9.main_0_v2");
        input.parse::<ModuleId>().unwrap()
    };
    assert_eq!(id.as_str(), "demo_2.calc9.main_0_v2");
    assert_eq!(id.to_string().parse::<ModuleId>().unwrap(), id);
}

#[test]
fn length_limit_applies_to_each_segment_not_the_whole_id() {
    let max = "a".repeat(64);
    let text = format!("{max}.{max}.{max}");
    assert_eq!(text.parse::<ModuleId>().unwrap().as_str(), text);
    assert!(format!("{max}a").parse::<Namespace>().is_err());
    assert_eq!(
        format!("demo.{max}a.main").parse::<ModuleId>(),
        Err(ParseIdError::InvalidSegment { position: 2 })
    );
}

#[test]
fn empty_segments_are_not_skipped() {
    for (text, position) in [(".b.c", 1), ("a..c", 2), ("a.b.", 3)] {
        assert_eq!(
            text.parse::<ModuleId>(),
            Err(ParseIdError::InvalidSegment { position })
        );
    }
}

#[test]
fn rejects_invalid_characters_and_separators_without_normalizing() {
    for text in [
        "", "0", "9a", "_a", "a_", "a__b", "A", "aB", "a-b", "a/b", " a", "a ", "a\n", "a\0",
        "中文", "a１", "é", "a_β",
    ] {
        assert_eq!(
            text.parse::<Namespace>(),
            Err(ParseIdError::InvalidSegment { position: 1 }),
            "{text:?}"
        );
    }
}
