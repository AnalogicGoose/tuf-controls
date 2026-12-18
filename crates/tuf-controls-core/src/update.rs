use std::cmp::Ordering;
use std::fmt;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use crate::error::HardwareError;

pub const GITHUB_REPO: &str = "AnalogicGoose/tuf-controls";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
}

impl FromStr for SemVer {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        let raw = trimmed.strip_prefix('v').unwrap_or(trimmed);
        let (core, pre) = match raw.split_once('-') {
            Some((c, p)) => (c, Some(p.to_string())),
            None => (raw, None),
        };

        let mut parts = core.split('.');
        let major = parts
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| format!("invalid version '{s}'"))?;
        let minor = parts
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| format!("invalid version '{s}'"))?;
        let patch = parts
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| format!("invalid version '{s}'"))?;

        if parts.next().is_some() {
            return Err(format!("invalid version '{s}'"));
        }

        Ok(Self {
            major,
            minor,
            patch,
            pre,
        })
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.pre {
            Some(pre) => write!(f, "{}.{}.{}-{}", self.major, self.minor, self.patch, pre),
            None => write!(f, "{}.{}.{}", self.major, self.minor, self.patch),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallMethod {
    UserLocal,
    Rpm,
    Deb,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub download_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: SemVer,
    pub html_url: String,
    pub notes: String,
    pub archive_asset: Option<ReleaseAsset>,
    pub rpm_asset: Option<ReleaseAsset>,
    pub deb_asset: Option<ReleaseAsset>,
    pub checksums_asset: Option<ReleaseAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    UpToDate {
        current: SemVer,
        latest: Option<SemVer>,
    },
    UpdateAvailable {
        current: SemVer,
        release: Box<ReleaseInfo>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallOutcome {
    Installed {
        version: SemVer,
        updated_binaries: Vec<PathBuf>,
    },
    ManualRequired {
        version: SemVer,
        release_url: String,
        reason: String,
    },
}

#[derive(Deserialize)]
struct GitHubReleaseDto {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GitHubAssetDto>,
}

#[derive(Deserialize)]
struct GitHubAssetDto {
    name: String,
    browser_download_url: String,
}

pub fn current_version() -> SemVer {
    CURRENT_VERSION.parse().unwrap_or(SemVer {
        major: 0,
        minor: 1,
        patch: 0,
        pre: None,
    })
}

fn target_arch() -> &'static str {
    std::env::consts::ARCH
}

fn configured_repo() -> String {
    std::env::var("TUF_CONTROLS_UPDATE_REPO")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| GITHUB_REPO.to_string())
}

pub fn parse_release_json(json: &str, arch: &str) -> Result<ReleaseInfo, HardwareError> {
    let dto: GitHubReleaseDto = serde_json::from_str(json).map_err(|err| {
        HardwareError::InvalidInput(format!("failed to parse GitHub release JSON: {err}"))
    })?;

    let version: SemVer = dto.tag_name.parse().map_err(HardwareError::InvalidInput)?;

    let expected_name = format!("tuf-controls-linux-{arch}.tar.gz");
    let archive_asset = dto
        .assets
        .iter()
        .find(|a| a.name == expected_name)
        .or_else(|| {
            dto.assets
                .iter()
                .find(|a| a.name.ends_with(".tar.gz") && a.name.contains(arch))
        })
        .map(|a| ReleaseAsset {
            name: a.name.clone(),
            download_url: a.browser_download_url.clone(),
        });

    let rpm_asset = dto
        .assets
        .iter()
        .find(|a| a.name.ends_with(".rpm") && a.name.contains(arch))
        .map(|a| ReleaseAsset {
            name: a.name.clone(),
            download_url: a.browser_download_url.clone(),
        });

    let deb_arch = match arch {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    };
    let deb_asset = dto
        .assets
        .iter()
        .find(|a| a.name.ends_with(".deb") && (a.name.contains(deb_arch) || a.name.contains(arch)))
        .map(|a| ReleaseAsset {
            name: a.name.clone(),
            download_url: a.browser_download_url.clone(),
        });

    let checksums_asset = dto
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS.txt" || a.name.eq_ignore_ascii_case("sha256sums"))
        .map(|a| ReleaseAsset {
            name: a.name.clone(),
            download_url: a.browser_download_url.clone(),
        });

    Ok(ReleaseInfo {
        tag: dto.tag_name,
        version,
        html_url: dto.html_url,
        notes: dto.body.trim().to_string(),
        archive_asset,
        rpm_asset,
        deb_asset,
        checksums_asset,
    })
}

pub fn detect_install_method() -> InstallMethod {
    match std::env::current_exe() {
        Ok(exe) => detect_install_method_for(&exe),
        Err(_) => InstallMethod::UserLocal,
    }
}

pub fn detect_install_method_for(exe: &Path) -> InstallMethod {
    let is_system_prefix = exe.starts_with("/usr") || exe.starts_with("/opt");
    if !is_system_prefix {
        return InstallMethod::UserLocal;
    }

    if Command::new("rpm")
        .args(["-qf"])
        .arg(exe)
        .output()
        .is_ok_and(|out| out.status.success())
    {
        return InstallMethod::Rpm;
    }

    if Command::new("dpkg")
        .args(["-S"])
        .arg(exe)
        .output()
        .is_ok_and(|out| out.status.success())
    {
        return InstallMethod::Deb;
    }

    InstallMethod::UserLocal
}

pub fn evaluate_release(current: SemVer, release: ReleaseInfo) -> UpdateStatus {
    if release.version > current {
        UpdateStatus::UpdateAvailable {
            current,
            release: Box::new(release),
        }
    } else {
        UpdateStatus::UpToDate {
            current,
            latest: Some(release.version),
        }
    }
}

pub fn verify_sha256_manifest(
    manifest: &str,
    filename: &str,
    actual_hash: &str,
) -> Result<(), HardwareError> {
    let actual = actual_hash.trim().to_ascii_lowercase();
    for line in manifest.lines() {
        let mut parts = line.split_whitespace();
        let Some(expected) = parts.next() else {
            continue;
        };
        let Some(name_raw) = parts.next() else {
            continue;
        };
        let name = name_raw.trim_start_matches('*');
        if name == filename || name.ends_with(&format!("/{filename}")) {
            if expected.eq_ignore_ascii_case(&actual) {
                return Ok(());
            }
            return Err(HardwareError::UnsafeOperation(format!(
                "SHA-256 checksum mismatch for {filename} (expected {expected}, got {actual})"
            )));
        }
    }

    Err(HardwareError::UnsafeOperation(format!(
        "checksum for {filename} not found in SHA256SUMS.txt"
    )))
}

pub fn replace_binary_atomic(source: &Path, target: &Path) -> Result<(), HardwareError> {
    let parent = target.parent().ok_or_else(|| {
        HardwareError::InvalidInput(format!("target path has no parent: {}", target.display()))
    })?;
    let file_name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "bin".to_string());
    let staging = parent.join(format!(".{file_name}.tuf-controls-update.tmp"));

    if let Err(err) = fs::copy(source, &staging) {
        return Err(HardwareError::from_io(target.to_path_buf(), err));
    }

    if let Err(err) = fs::set_permissions(&staging, fs::Permissions::from_mode(0o755)) {
        let _ = fs::remove_file(&staging);
        return Err(HardwareError::from_io(staging, err));
    }

    if let Err(err) = fs::rename(&staging, target) {
        let _ = fs::remove_file(&staging);
        return Err(HardwareError::from_io(target.to_path_buf(), err));
    }

    Ok(())
}

pub fn check_for_update() -> Result<UpdateStatus, HardwareError> {
    let repo = configured_repo();
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let current = current_version();

    match fetch_github_json(&url)? {
        Some(body) => {
            let release = parse_release_json(&body, target_arch())?;
            Ok(evaluate_release(current, release))
        }
        None => Ok(UpdateStatus::UpToDate {
            current,
            latest: None,
        }),
    }
}

fn fetch_github_json(url: &str) -> Result<Option<String>, HardwareError> {
    let ua = format!("tuf-controls/{CURRENT_VERSION}");
    let curl_res = Command::new("curl")
        .args([
            "-sSL",
            "--connect-timeout",
            "5",
            "--max-time",
            "15",
            "-w",
            "\n%{http_code}",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: {ua}"),
            url,
        ])
        .output();

    match curl_res {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            let Some((body, code_str)) = text.trim_end().rsplit_once('\n') else {
                return Err(HardwareError::CommandFailed {
                    command: "curl".to_string(),
                    message: "unexpected empty response from GitHub API".to_string(),
                });
            };
            match code_str.trim() {
                "200" => Ok(Some(body.to_string())),
                "404" => Ok(None),
                other => Err(HardwareError::CommandFailed {
                    command: "curl".to_string(),
                    message: format!("GitHub API returned HTTP {other}"),
                }),
            }
        }
        Ok(out) => Err(HardwareError::CommandFailed {
            command: "curl".to_string(),
            message: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        }),
        Err(err) if err.kind() == io::ErrorKind::NotFound => fetch_with_wget(url, &ua),
        Err(err) => Err(HardwareError::CommandFailed {
            command: "curl".to_string(),
            message: err.to_string(),
        }),
    }
}

fn fetch_with_wget(url: &str, ua: &str) -> Result<Option<String>, HardwareError> {
    let out = Command::new("wget")
        .args([
            "-qO-",
            "--timeout=15",
            "--header=Accept: application/vnd.github+json",
            &format!("--user-agent={ua}"),
            url,
        ])
        .output()
        .map_err(|err| HardwareError::CommandFailed {
            command: "wget".to_string(),
            message: format!("{err} (neither curl nor wget is available)"),
        })?;

    if out.status.success() {
        Ok(Some(String::from_utf8_lossy(&out.stdout).to_string()))
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        if stderr.contains("404") {
            Ok(None)
        } else {
            Err(HardwareError::CommandFailed {
                command: "wget".to_string(),
                message: stderr.trim().to_string(),
            })
        }
    }
}

fn download_file(url: &str, dest: &Path) -> Result<(), HardwareError> {
    let ua = format!("tuf-controls/{CURRENT_VERSION}");
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "10",
            "--max-time",
            "120",
            "-H",
            &format!("User-Agent: {ua}"),
            "-o",
        ])
        .arg(dest)
        .arg(url)
        .output()
        .map_err(|err| HardwareError::CommandFailed {
            command: "curl".to_string(),
            message: err.to_string(),
        })?;

    if out.status.success() {
        Ok(())
    } else {
        Err(HardwareError::CommandFailed {
            command: "curl".to_string(),
            message: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        })
    }
}

fn compute_sha256(path: &Path) -> Result<String, HardwareError> {
    let out = Command::new("sha256sum")
        .arg(path)
        .output()
        .map_err(|err| HardwareError::CommandFailed {
            command: "sha256sum".to_string(),
            message: err.to_string(),
        })?;

    if !out.status.success() {
        return Err(HardwareError::CommandFailed {
            command: "sha256sum".to_string(),
            message: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    stdout
        .split_whitespace()
        .next()
        .map(ToString::to_string)
        .ok_or_else(|| HardwareError::CommandFailed {
            command: "sha256sum".to_string(),
            message: "empty sha256sum output".to_string(),
        })
}

fn find_file_recursive(root: &Path, target_name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_file_recursive(&path, target_name) {
                return Some(found);
            }
        } else if path.file_name().and_then(|n| n.to_str()) == Some(target_name) {
            return Some(path);
        }
    }
    None
}

pub fn install_release(release: &ReleaseInfo) -> Result<InstallOutcome, HardwareError> {
    match detect_install_method() {
        InstallMethod::Rpm => {
            let url = release
                .rpm_asset
                .as_ref()
                .map(|a| a.download_url.clone())
                .unwrap_or_else(|| release.html_url.clone());
            return Ok(InstallOutcome::ManualRequired {
                version: release.version.clone(),
                release_url: url,
                reason: "Installed via RPM — update with `sudo dnf upgrade tuf-controls` or install the new .rpm package.".to_string(),
            });
        }
        InstallMethod::Deb => {
            let url = release
                .deb_asset
                .as_ref()
                .map(|a| a.download_url.clone())
                .unwrap_or_else(|| release.html_url.clone());
            return Ok(InstallOutcome::ManualRequired {
                version: release.version.clone(),
                release_url: url,
                reason: "Installed via DEB/APT — update with `sudo apt upgrade tuf-controls` or install the new .deb package.".to_string(),
            });
        }
        InstallMethod::UserLocal => {}
    }

    let Some(asset) = &release.archive_asset else {
        return Ok(InstallOutcome::ManualRequired {
            version: release.version.clone(),
            release_url: release.html_url.clone(),
            reason: format!(
                "no prebuilt Linux {} archive found in release {}",
                target_arch(),
                release.tag
            ),
        });
    };

    let current_exe = std::env::current_exe().map_err(|err| HardwareError::CommandFailed {
        command: "current_exe".to_string(),
        message: err.to_string(),
    })?;
    let Some(install_dir) = current_exe.parent() else {
        return Ok(InstallOutcome::ManualRequired {
            version: release.version.clone(),
            release_url: release.html_url.clone(),
            reason: "could not determine installation directory".to_string(),
        });
    };

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_dir = std::env::temp_dir().join(format!("tuf_controls_update_{nonce}"));
    fs::create_dir_all(&temp_dir).map_err(|err| HardwareError::from_io(temp_dir.clone(), err))?;

    let result = install_in_temp_dir(release, asset, install_dir, &temp_dir);
    let _ = fs::remove_dir_all(&temp_dir);
    result
}

fn install_in_temp_dir(
    release: &ReleaseInfo,
    asset: &ReleaseAsset,
    install_dir: &Path,
    temp_dir: &Path,
) -> Result<InstallOutcome, HardwareError> {
    let archive_path = temp_dir.join(&asset.name);
    download_file(&asset.download_url, &archive_path)?;

    if let Some(sums_asset) = &release.checksums_asset {
        let sums_path = temp_dir.join(&sums_asset.name);
        download_file(&sums_asset.download_url, &sums_path)?;
        let manifest = fs::read_to_string(&sums_path)
            .map_err(|err| HardwareError::from_io(sums_path.clone(), err))?;
        let actual = compute_sha256(&archive_path)?;
        verify_sha256_manifest(&manifest, &asset.name, &actual)?;
    }

    let extract_dir = temp_dir.join("extracted");
    fs::create_dir_all(&extract_dir)
        .map_err(|err| HardwareError::from_io(extract_dir.clone(), err))?;

    let tar_out = Command::new("tar")
        .args(["-xzf"])
        .arg(&archive_path)
        .arg("-C")
        .arg(&extract_dir)
        .output()
        .map_err(|err| HardwareError::CommandFailed {
            command: "tar".to_string(),
            message: err.to_string(),
        })?;

    if !tar_out.status.success() {
        return Err(HardwareError::CommandFailed {
            command: "tar -xzf".to_string(),
            message: String::from_utf8_lossy(&tar_out.stderr).trim().to_string(),
        });
    }

    let mut updated_binaries = Vec::new();
    for bin_name in ["tuf-controls", "tuf-controls-gui"] {
        let Some(new_bin) = find_file_recursive(&extract_dir, bin_name) else {
            continue;
        };
        let target_bin = install_dir.join(bin_name);
        if target_bin.exists()
            || std::env::current_exe()
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy() == bin_name))
                .unwrap_or(false)
        {
            replace_binary_atomic(&new_bin, &target_bin)?;
            updated_binaries.push(target_bin);
        }
    }

    if updated_binaries.is_empty() {
        return Ok(InstallOutcome::ManualRequired {
            version: release.version.clone(),
            release_url: release.html_url.clone(),
            reason: "release archive did not contain matching tuf-controls binaries".to_string(),
        });
    }

    // Refresh user-local SVG icon if included in the archive.
    if let Some(svg_src) = find_file_recursive(&extract_dir, "tuf-controls.svg")
        && let Ok(home) = std::env::var("HOME")
    {
        let svg_dst =
            PathBuf::from(home).join(".local/share/icons/hicolor/scalable/apps/tuf-controls.svg");
        if let Some(parent) = svg_dst.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::copy(svg_src, svg_dst);
    }

    Ok(InstallOutcome::Installed {
        version: release.version.clone(),
        updated_binaries,
    })
}

pub fn restart_current_app() -> Result<(), HardwareError> {
    let exe = std::env::current_exe().map_err(|err| HardwareError::CommandFailed {
        command: "current_exe".to_string(),
        message: err.to_string(),
    })?;
    let args: Vec<_> = std::env::args_os().skip(1).collect();

    Command::new(&exe)
        .args(args)
        .spawn()
        .map_err(|err| HardwareError::CommandFailed {
            command: exe.display().to_string(),
            message: err.to_string(),
        })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_orders_semver_cleanly() {
        let v010: SemVer = "0.1.0".parse().unwrap();
        let v020_rc: SemVer = "v0.2.0-rc.1".parse().unwrap();
        let v020: SemVer = "v0.2.0".parse().unwrap();

        assert!(v020_rc > v010);
        assert!(v020 > v020_rc);
        assert_eq!(v020.to_string(), "0.2.0");
        assert!("not-a-version".parse::<SemVer>().is_err());
    }

    #[test]
    fn parses_github_release_json_and_picks_arch_asset() {
        let json = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/AnalogicGoose/tuf-controls/releases/tag/v0.2.0",
            "body": "Added fan curve presets",
            "assets": [
                {
                    "name": "tuf-controls-linux-aarch64.tar.gz",
                    "browser_download_url": "https://example.com/aarch64.tar.gz"
                },
                {
                    "name": "tuf-controls-linux-x86_64.tar.gz",
                    "browser_download_url": "https://example.com/x86_64.tar.gz"
                },
                {
                    "name": "tuf-controls-0.2.0-1.x86_64.rpm",
                    "browser_download_url": "https://example.com/tuf-controls.rpm"
                },
                {
                    "name": "tuf-controls_0.2.0-1_amd64.deb",
                    "browser_download_url": "https://example.com/tuf-controls.deb"
                },
                {
                    "name": "SHA256SUMS.txt",
                    "browser_download_url": "https://example.com/SHA256SUMS.txt"
                }
            ]
        }"#;

        let release = parse_release_json(json, "x86_64").unwrap();
        assert_eq!(release.version, "0.2.0".parse().unwrap());
        assert_eq!(
            release.archive_asset.as_ref().unwrap().name,
            "tuf-controls-linux-x86_64.tar.gz"
        );
        assert_eq!(
            release.rpm_asset.as_ref().unwrap().name,
            "tuf-controls-0.2.0-1.x86_64.rpm"
        );
        assert_eq!(
            release.deb_asset.as_ref().unwrap().name,
            "tuf-controls_0.2.0-1_amd64.deb"
        );
        assert_eq!(
            release.checksums_asset.as_ref().unwrap().name,
            "SHA256SUMS.txt"
        );
    }

    #[test]
    fn user_local_paths_always_detect_as_user_local() {
        assert_eq!(
            detect_install_method_for(Path::new("/home/user/.local/bin/tuf-controls")),
            InstallMethod::UserLocal
        );
    }

    #[test]
    fn evaluates_up_to_date_vs_update_available() {
        let release = ReleaseInfo {
            tag: "v0.2.0".to_string(),
            version: "0.2.0".parse().unwrap(),
            html_url: "https://example.com".to_string(),
            notes: String::new(),
            archive_asset: None,
            rpm_asset: None,
            deb_asset: None,
            checksums_asset: None,
        };

        assert!(matches!(
            evaluate_release("0.1.0".parse().unwrap(), release.clone()),
            UpdateStatus::UpdateAvailable { .. }
        ));
        assert!(matches!(
            evaluate_release("0.2.0".parse().unwrap(), release),
            UpdateStatus::UpToDate {
                latest: Some(_),
                ..
            }
        ));
    }

    #[test]
    fn verifies_sha256_manifest_and_rejects_mismatch() {
        let manifest = "deadbeef  tuf-controls-linux-x86_64.tar.gz\n";
        assert!(
            verify_sha256_manifest(manifest, "tuf-controls-linux-x86_64.tar.gz", "DEADBEEF")
                .is_ok()
        );
        assert!(matches!(
            verify_sha256_manifest(manifest, "tuf-controls-linux-x86_64.tar.gz", "cafebabe"),
            Err(HardwareError::UnsafeOperation(_))
        ));
    }

    #[test]
    fn replaces_binary_atomically_with_executable_mode() {
        let dir = std::env::temp_dir().join("tuf_controls_test_atomic_replace");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let src = dir.join("new_bin");
        let dst = dir.join("tuf-controls");
        fs::write(&src, b"new-binary-bytes").unwrap();
        fs::write(&dst, b"old-binary-bytes").unwrap();

        replace_binary_atomic(&src, &dst).unwrap();

        assert_eq!(fs::read(&dst).unwrap(), b"new-binary-bytes");
        let mode = fs::metadata(&dst).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0o111);

        let _ = fs::remove_dir_all(&dir);
    }
}
