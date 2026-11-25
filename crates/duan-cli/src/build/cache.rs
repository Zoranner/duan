//! 生成运行器构建缓存键
//!
//! 键覆盖包集合、特性、锁文件、构建配置、目标三元组和工具链。

use std::fmt::Write;

use duan::scenario::Manifest;

use crate::build::BuildProfile;

/// 计算稳定缓存键
pub fn cache_key(
    manifest: &Manifest,
    profile: BuildProfile,
    target: &str,
    toolchain: &str,
    lock: Option<&str>,
) -> String {
    let mut input = String::new();
    let mut packages: Vec<_> = manifest.packages.iter().collect();
    packages.sort_by(|left, right| left.id.cmp(&right.id));
    for package in packages {
        let mut features = package.features.clone();
        features.sort();
        writeln!(
            input,
            "{}|{:?}|{:?}|{:?}|{:?}",
            package.id, package.version, package.path, package.registry, features
        )
        .expect("write cache input");
    }
    writeln!(input, "profile={profile:?}").expect("write cache input");
    writeln!(input, "target={target}").expect("write cache input");
    writeln!(input, "toolchain={toolchain}").expect("write cache input");
    writeln!(input, "lock={}", lock.unwrap_or_default()).expect("write cache input");

    format!("{:016x}", fnv1a(input.as_bytes()))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}
