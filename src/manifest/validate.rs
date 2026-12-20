use super::PackageManifest;
use crate::{identity::ModuleId, version::ProtocolVersion};
use std::fmt;

/// 描述合法，但目标宿主不支持某个模块声明的确切协议版本。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedProtocol {
    /// 模块在声明数组中的下标，从 0 开始。
    pub index: usize,
    pub module: ModuleId,
    pub protocol: ProtocolVersion,
}

impl fmt::Display for UnsupportedProtocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "modules[{}].protocol：宿主不支持模块 {} 声明的协议 {}",
            self.index, self.module, self.protocol
        )
    }
}

impl std::error::Error for UnsupportedProtocol {}

impl PackageManifest {
    /// 对照调用者明确给出的支持集预检整个包，按声明顺序报告首个不兼容模块。
    /// 不推断缺失版本、不协商降级，也不改变描述或任何模块的启用状态。
    pub fn check_protocols(
        &self,
        supported: &[ProtocolVersion],
    ) -> Result<(), UnsupportedProtocol> {
        for (index, module) in self.modules().iter().enumerate() {
            if !supported.contains(&module.protocol) {
                return Err(UnsupportedProtocol {
                    index,
                    module: module.id.clone(),
                    protocol: module.protocol,
                });
            }
        }
        Ok(())
    }
}
