//! 软件包的静态核心描述。只检查内存中的声明，不读取文件、执行命令或授予权限。
//! 协议是否受当前宿主支持、服务是否可用，均不属于描述自身的合法性。

mod error;
mod model;

pub use error::ManifestError;
pub use model::{
    CommandSpec, MANIFEST_VERSION, ModuleManifest, PackageManifest, ServiceRequirement,
};
