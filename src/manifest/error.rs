use crate::identity::{ModuleId, ServiceId};
use std::fmt;

/// 静态声明错误。不在诊断中回显命令或参数内容。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    UnsupportedFormat(i64),
    NoModules,
    ForeignModule(ModuleId),
    DuplicateModule(ModuleId),
    DuplicateRequirement {
        module: ModuleId,
        service: ServiceId,
    },
    MissingProgram,
    InvalidProgram,
    /// 在 command 数组中的下标，程序入口为 0。
    NulInCommand {
        index: usize,
    },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFormat(version) => write!(f, "不支持的描述格式版本 {version}"),
            Self::NoModules => f.write_str("软件包必须包含至少一个模块"),
            Self::ForeignModule(id) => write!(f, "模块 {id} 不属于当前软件包"),
            Self::DuplicateModule(id) => write!(f, "模块 {id} 重复声明"),
            Self::DuplicateRequirement { module, service } => {
                write!(f, "模块 {module} 重复声明对 {service} 的依赖")
            }
            Self::MissingProgram => f.write_str("command 缺少程序入口"),
            Self::InvalidProgram => {
                f.write_str("command[0] 应为包内显式相对文件路径，不能含 .. 路径段")
            }
            Self::NulInCommand { index } => write!(f, "command[{index}] 不能包含 NUL"),
        }
    }
}

impl std::error::Error for ManifestError {}

/// 读取失败、文件格式错误和包内声明冲突分别处理。位置按 UTF-8 字节计，从 0 开始。
#[derive(Debug)]
pub enum LoadError {
    Io(std::io::Error),
    NotRegularFile,
    TooLarge,
    Syntax { offset: Option<usize> },
    Field { path: String, reason: &'static str },
    Invalid { path: String, source: ManifestError },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "读取 package.toml 失败：{err}"),
            Self::NotRegularFile => f.write_str("package.toml 必须是普通文件"),
            Self::TooLarge => write!(f, "软件包描述超过 {} 字节", super::MAX_MANIFEST_BYTES),
            Self::Syntax { offset: Some(n) } => write!(f, "TOML 语法错误，字节偏移 {n}"),
            Self::Syntax { offset: None } => f.write_str("TOML 语法错误"),
            Self::Field { path, reason } => write!(f, "{path}：{reason}"),
            Self::Invalid { path, source } => write!(f, "{path}：{source}"),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::Invalid { source, .. } => Some(source),
            _ => None,
        }
    }
}
