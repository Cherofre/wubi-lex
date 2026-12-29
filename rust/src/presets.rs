//! Optional, explicit preset downloads. The external display manifest cannot
//! supply a server, a writable path or a trusted hash.
use crate::storage::{Store, hash};
use anyhow::{Context, Result, ensure};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub const FLYPY: &str = "lex/xhyx.lex.lzma";
pub fn known(relative: &str) -> Option<&'static str> {
    static FILES: OnceLock<HashMap<String, String>> = OnceLock::new();
    FILES
        .get_or_init(|| {
            serde_json::from_str(include_str!("../presets.json")).expect("preset manifest")
        })
        .get(relative)
        .map(String::as_str)
}

pub fn available(home: &Path, resources: &Path, relative: &str) -> bool {
    known(relative).is_some()
        && (resources.join(relative).is_file() || home.join("presets").join(relative).is_file())
}

fn retrieve(
    home: &Path,
    resources: &Path,
    relative: &str,
    fetch: impl FnOnce(&str) -> Result<Vec<u8>>,
) -> Result<PathBuf> {
    let expected = known(relative).context("预设不在发布清单中")?;
    let bundled = resources.join(relative);
    let root = Store::system_recovery(home)?;
    let cache = root.resolve(&format!("presets/{relative}"))?;
    for path in [bundled, cache.clone()] {
        if path.try_exists()? {
            ensure!(
                hash(&fs::read(&path)?) == expected,
                "预设文件校验不通过，请检查 {}",
                path.display()
            );
            return Ok(path);
        }
    }
    let bytes = fetch(&format!("https://wubi.aardio.com/download/{relative}"))?;
    ensure!(
        hash(&bytes) == expected,
        "上游词库与当前版本不一致，已停止下载。可使用「从文件导入」"
    );
    let dir = cache.parent().context("缺少预设目录")?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    std::io::Write::write_all(&mut tmp, &bytes)?;
    tmp.persist_noclobber(&cache)?;
    Ok(cache)
}

pub fn get(home: &Path, resources: &Path, relative: &str) -> Result<PathBuf> {
    retrieve(home, resources, relative, |url| {
        #[cfg(windows)]
        let mut cmd = {
            use std::os::windows::process::CommandExt;
            let mut c = std::process::Command::new(
                PathBuf::from(std::env::var_os("WINDIR").context("缺少 Windows 目录")?)
                    .join("System32/curl.exe"),
            );
            c.creation_flags(0x08000000);
            c
        };
        #[cfg(not(windows))]
        let mut cmd = std::process::Command::new("curl");
        let result = cmd
            .args([
                "--disable",
                "--proto",
                "=https",
                "--fail",
                "--silent",
                "--max-time",
                "60",
                "--max-filesize",
                "33554432",
                url,
            ])
            .output()
            .context("无法启动 curl，请从本地文件导入")?;
        ensure!(
            result.status.success(),
            "未能从 wubi.aardio.com 下载预设，请检查网络或从本地文件导入"
        );
        Ok(result.stdout)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_verified_presets_are_cached() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert!(retrieve(root, root, "../other.lex.lzma", |_| panic!()).is_err());
        assert!(
            retrieve(root, root, FLYPY, |url| {
                assert_eq!(url, "https://wubi.aardio.com/download/lex/xhyx.lex.lzma");
                Ok(vec![1, 2, 3])
            })
            .is_err()
        );
        assert!(!available(root, root, FLYPY));
        let file = root.join("presets").join(FLYPY);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"local").unwrap();
        assert!(retrieve(root, root, FLYPY, |_| panic!()).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"local");
    }
}
