//! 从 TOML 文本或包目录静态读取描述，不执行命令或授予权限。
//! 协议是否受当前宿主支持、服务是否可用，均不属于描述自身的合法性。

mod error;
mod model;
mod parse;
mod validate;

pub use error::{LoadError, ManifestError};
pub use model::{
    CommandSpec, MANIFEST_VERSION, ModuleManifest, PackageManifest, ServiceRequirement,
};
pub use parse::MAX_MANIFEST_BYTES;
pub use validate::UnsupportedProtocol;
