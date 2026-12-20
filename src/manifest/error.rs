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
