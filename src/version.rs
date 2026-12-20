//! 软件版本、服务契约版本和宿主通信协议版本。
//!
//! 相同的两段式语法不代表相同的兼容规则：服务检查最低要求，协议检查集合成员。
//!
//! ```
//! use tenon_host::version::{ProtocolVersion, ServiceVersion};
//!
//! let offered: ServiceVersion = "1.3".parse()?;
//! assert!(offered.satisfies(&"1.1".parse()?));
//!
//! let supported: [ProtocolVersion; 2] = ["1.0".parse()?, "1.3".parse()?];
//! assert!(!supported.contains(&"1.1".parse()?));
//! # Ok::<(), tenon_host::version::ParsePairError>(())
//! ```
//!
//! ```compile_fail
//! use tenon_host::version::{ProtocolVersion, ServiceVersion};
//!
//! let protocol: ProtocolVersion = "1.0".parse().unwrap();
//! let service: ServiceVersion = protocol;
//! ```

use std::{cmp::Ordering, fmt, str::FromStr};

/// Tenon、软件包和模块分别声明的软件版本。三个核心数字均以 `u64` 表示。
///
/// `==` 比较完整版本，包括构建元数据。不要用完整标识的排序推断升级顺序。
///
/// ```
/// use tenon_host::version::SoftwareVersion;
///
/// let a: SoftwareVersion = "1.0.0+linux".parse()?;
/// let b: SoftwareVersion = "1.0.0+windows".parse()?;
/// assert_ne!(a, b);
/// assert!(a.cmp_precedence(&b).is_eq());
/// # Ok::<(), tenon_host::version::ParseSoftwareVersionError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SoftwareVersion(semver::Version);

impl SoftwareVersion {
    /// 按 SemVer 优先级比较，忽略构建元数据，保留预发布版本的排序规则。
    pub fn cmp_precedence(&self, other: &Self) -> Ordering {
        self.0.cmp_precedence(&other.0)
    }
}

impl FromStr for SoftwareVersion {
    type Err = ParseSoftwareVersionError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        semver::Version::parse(text)
            .map(Self)
            .map_err(ParseSoftwareVersionError)
    }
}

impl fmt::Display for SoftwareVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// 无法将输入解析为完整的软件版本。
#[derive(Debug)]
pub struct ParseSoftwareVersionError(semver::Error);

impl fmt::Display for ParseSoftwareVersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "软件版本无效：{}", self.0)
    }
}

impl std::error::Error for ParseSoftwareVersionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

/// 服务契约版本。提供者声明能力，消费者声明最低要求。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ServiceVersion {
    pub major: u32,
    pub minor: u32,
}

impl ServiceVersion {
    /// 仅当主版本相同且提供者的次版本不低于要求时返回 `true`。
    pub fn satisfies(&self, required: &Self) -> bool {
        self.major == required.major && self.minor >= required.minor
    }
}

/// 模块实际使用的通信协议版本。宿主必须明确支持该版本，不能按大小推断。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProtocolVersion {
    pub major: u32,
    pub minor: u32,
}

/// 服务和协议的两段式版本语法错误。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsePairError;

impl fmt::Display for ParsePairError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("版本应为 MAJOR.MINOR，每段须为无前导零的十进制 u32")
    }
}

impl std::error::Error for ParsePairError {}

fn parse_component(text: &str) -> Result<u32, ParsePairError> {
    // u32 的解析器接受前导 '+' 和前导零，契约不接受这两种写法。
    if text.is_empty()
        || (text.len() > 1 && text.starts_with('0'))
        || !text.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(ParsePairError);
    }
    text.parse().map_err(|_| ParsePairError)
}

fn parse_pair(text: &str) -> Result<(u32, u32), ParsePairError> {
    let (major, minor) = text.split_once('.').ok_or(ParsePairError)?;
    Ok((parse_component(major)?, parse_component(minor)?))
}

impl FromStr for ServiceVersion {
    type Err = ParsePairError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (major, minor) = parse_pair(text)?;
        Ok(Self { major, minor })
    }
}

impl fmt::Display for ServiceVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl FromStr for ProtocolVersion {
    type Err = ParsePairError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (major, minor) = parse_pair(text)?;
        Ok(Self { major, minor })
    }
}

impl fmt::Display for ProtocolVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}
