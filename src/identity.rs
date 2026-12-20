//! 模块、包、服务及命名空间的身份。解析只检查语法，不授予信任或权限。
//!
//! ```
//! use tenon_host::identity::ModuleId;
//!
//! let module: ModuleId = "demo.calculator.main".parse()?;
//! assert_eq!(module.as_str(), "demo.calculator.main");
//! # Ok::<(), tenon_host::identity::ParseIdError>(())
//! ```
//!
//! 包和服务即使使用相同文本，也不能互相替代：
//!
//! ```compile_fail
//! use tenon_host::identity::{PackageId, ServiceId};
//!
//! let package: PackageId = "demo.calculator".parse().unwrap();
//! let service: ServiceId = package;
//! ```

use std::{fmt, str::FromStr};

/// 身份解析失败。段的位置从 1 开始，错误中不保留原始输入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseIdError {
    WrongSegmentCount { expected: usize, actual: usize },
    InvalidSegment { position: usize },
}

impl fmt::Display for ParseIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongSegmentCount { expected, actual } => {
                write!(f, "身份应有 {expected} 段，实际为 {actual} 段")
            }
            Self::InvalidSegment { position } => {
                write!(
                    f,
                    "第 {position} 段无效：应为 1–64 个 ASCII 字符，以小写字母开头，仅含小写字母、数字及分隔用的单个下划线"
                )
            }
        }
    }
}

impl std::error::Error for ParseIdError {}

fn valid_segment(segment: &str) -> bool {
    // 合法字符均是 ASCII，因此字节长度就是字符数。
    (1..=64).contains(&segment.len())
        && segment.starts_with(|c: char| c.is_ascii_lowercase())
        && segment.split('_').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

fn validate(text: &str, expected: usize) -> Result<(), ParseIdError> {
    let segments = text.split('.');
    let actual = segments.clone().count();
    if actual != expected {
        return Err(ParseIdError::WrongSegmentCount { expected, actual });
    }
    for (index, segment) in segments.enumerate() {
        if !valid_segment(segment) {
            return Err(ParseIdError::InvalidSegment {
                position: index + 1,
            });
        }
    }
    Ok(())
}

// 只复用类型定义和接口；每次展开都生成独立的类型，而不是 String 的别名。
macro_rules! identity {
    ($name:ident, $segments:literal, $description:literal) => {
        #[doc = $description]
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// 借用完整身份文本，不复制字符串。
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl FromStr for $name {
            type Err = ParseIdError;

            fn from_str(text: &str) -> Result<Self, Self::Err> {
                validate(text, $segments)?;
                Ok(Self(text.to_owned()))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

identity!(Namespace, 1, "命名空间，例如 `demo`。");
identity!(PackageId, 2, "软件包身份，例如 `demo.calculator`。");
identity!(ModuleId, 3, "模块身份，例如 `demo.calculator.main`。");
identity!(ServiceId, 2, "服务身份，例如 `demo.arithmetic`，不含版本。");
