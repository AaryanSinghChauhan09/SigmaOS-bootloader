#![forbid(unsafe_code)]
//! SigmaOS-bootloader: Unified bootloader configuration with OOPS principles
//!
//! OOPS Principles Applied:
//! - Abstraction: Bootloader trait provides abstraction for different bootloaders
//! - Polymorphism: Different bootloaders used interchangeably
//! - Encapsulation: Internal implementation details hidden
//! - Interface Segregation: Small, focused trait methods
//! - Dependency Inversion: Depend on Bootloader trait, not concrete implementations
//!
//! Design Patterns:
//! - Strategy Pattern: Different bootloader strategies
//! - Factory Pattern: BootloaderFactory creates appropriate bootloader
//! - Template Method: BootloaderManager defines workflow
//! - Command Pattern: Boot operations as commands

use std::error::Error;
use std::fmt;

/// A boot entry (EFI BootXXXX).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootEntry {
    pub id: String,
    pub title: String,
    pub loader: String,
    pub options: Vec<String>,
}

/// Bootloader configuration.
#[derive(Debug, Default)]
pub struct BootloaderConfig {
    pub entries: Vec<BootEntry>,
    pub default: Option<String>,
    pub timeout_sec: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootloaderError {
    InvalidBootloaderType(String),
    InvalidEntryValue(String),
    DuplicateEntry(String),
    EntryNotFound(String),
    InvalidTimeout,
    InstallFailed(String),
    UninstallFailed(String),
}

impl fmt::Display for BootloaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBootloaderType(kind) => write!(f, "unknown bootloader type: {kind}"),
            Self::InvalidEntryValue(value) => write!(f, "invalid boot entry value: {value}"),
            Self::DuplicateEntry(id) => write!(f, "duplicate entry {:?}", id),
            Self::EntryNotFound(id) => write!(f, "entry {:?} not found", id),
            Self::InvalidTimeout => write!(f, "timeout must be non-negative"),
            Self::InstallFailed(msg) => write!(f, "install failed: {}", msg),
            Self::UninstallFailed(msg) => write!(f, "uninstall failed: {}", msg),
        }
    }
}

impl std::error::Error for BootloaderError {}

fn validate_kernel_entry(
    version: &str,
    kernel_path: &str,
    initrd_path: &str,
) -> Result<(), BootloaderError> {
    validate_kernel_version(version)?;
    for (label, path) in [("kernel path", kernel_path), ("initrd path", initrd_path)] {
        if !path.starts_with('/')
            || path[1..].is_empty()
            || !path
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '+' | '-'))
            || path.split('/').any(|part| part == "." || part == "..")
        {
            return Err(BootloaderError::InvalidEntryValue(label.into()));
        }
    }
    Ok(())
}

fn validate_kernel_version(version: &str) -> Result<(), BootloaderError> {
    if version.is_empty()
        || !version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
    {
        return Err(BootloaderError::InvalidEntryValue("kernel version".into()));
    }
    Ok(())
}

fn validate_entry_id(entry_id: &str) -> Result<(), BootloaderError> {
    if entry_id.is_empty()
        || !entry_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-' | ' '))
    {
        return Err(BootloaderError::InvalidEntryValue("entry id".into()));
    }
    Ok(())
}

impl BootloaderConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_entry(&mut self, entry: BootEntry) -> Result<(), BootloaderError> {
        if self.entries.iter().any(|e| e.id == entry.id) {
            return Err(BootloaderError::DuplicateEntry(entry.id));
        }
        self.entries.push(entry);
        Ok(())
    }

    pub fn set_default(&mut self, id: impl Into<String>) {
        self.default = Some(id.into());
    }

    pub fn set_timeout(&mut self, sec: u32) {
        self.timeout_sec = sec;
    }

    pub fn default_entry(&self) -> Option<&BootEntry> {
        self.default
            .as_ref()
            .and_then(|id| self.entries.iter().find(|e| e.id == *id))
            .or_else(|| self.entries.first())
    }
}

/// Bootloader trait - Abstraction for different bootloader implementations
/// This allows polymorphism - any bootloader can be used interchangeably
pub trait Bootloader {
    /// Install the bootloader
    fn install(&self) -> Result<(), Box<dyn Error>>;

    /// Uninstall the bootloader
    fn uninstall(&self) -> Result<(), Box<dyn Error>>;

    /// Add a kernel entry
    fn add_kernel_entry(
        &self,
        kernel_version: &str,
        kernel_path: &str,
        initrd_path: &str,
    ) -> Result<(), Box<dyn Error>>;

    /// Remove a kernel entry
    fn remove_kernel_entry(&self, kernel_version: &str) -> Result<(), Box<dyn Error>>;

    /// Set default boot entry
    fn set_default_entry(&self, entry_id: &str) -> Result<(), Box<dyn Error>>;

    /// List all boot entries
    fn list_entries(&self) -> Result<Vec<BootEntry>, Box<dyn Error>>;

    /// Enable Secure Boot
    fn enable_secure_boot(&self) -> Result<(), Box<dyn Error>>;

    /// Disable Secure Boot
    fn disable_secure_boot(&self) -> Result<(), Box<dyn Error>>;
}

/// Systemd-boot implementation
pub struct SystemdBoot {
    esp_path: String,
}

impl SystemdBoot {
    pub fn new(esp_path: &str) -> Self {
        Self {
            esp_path: esp_path.to_string(),
        }
    }

    fn loader_dir(&self) -> std::path::PathBuf {
        std::path::Path::new(&self.esp_path).join("loader")
    }

    fn entries_dir(&self) -> std::path::PathBuf {
        self.loader_dir().join("entries")
    }

    /// Locate the systemd-boot EFI binary to install.
    fn sd_boot_binary() -> Result<std::path::PathBuf, Box<dyn Error>> {
        if let Ok(p) = std::env::var("SIGMAOS_SD_BOOT_EFI") {
            let p = std::path::PathBuf::from(p);
            if p.is_file() {
                return Ok(p);
            }
            return Err(format!("SIGMAOS_SD_BOOT_EFI {} is not a file", p.display()).into());
        }
        for c in [
            "/usr/lib/systemd/boot/efi/systemd-bootx64.efi",
            "/usr/lib/systemd/boot/systemd-bootx64.efi",
            "/usr/lib/systemd/boot/efi/systemd-bootia32.efi",
        ] {
            let p = std::path::PathBuf::from(c);
            if p.is_file() {
                return Ok(p);
            }
        }
        Err("systemd-boot EFI binary not found (set SIGMAOS_SD_BOOT_EFI)".into())
    }

    /// Copy the boot binary and create loader.conf + entries dir.
    /// Does not touch NVRAM — `install()` adds that step.
    fn install_files(&self, bin: &std::path::Path) -> Result<(), Box<dyn Error>> {
        use std::fs;
        let esp = std::path::Path::new(&self.esp_path);
        if !esp.is_dir() {
            return Err(format!("ESP path {} does not exist", self.esp_path).into());
        }
        let efi_systemd = esp.join("EFI/systemd");
        fs::create_dir_all(&efi_systemd)?;
        fs::copy(bin, efi_systemd.join("systemd-bootx64.efi"))?;
        let boot_dir = esp.join("EFI/BOOT");
        fs::create_dir_all(&boot_dir)?;
        fs::copy(bin, boot_dir.join("BOOTX64.EFI"))?;
        fs::create_dir_all(self.entries_dir())?;
        let conf = self.loader_dir().join("loader.conf");
        if !conf.exists() {
            fs::write(&conf, "timeout 3\ndefault sigmaos\n")?;
        }
        Ok(())
    }

    /// Register a UEFI NVRAM boot entry pointing at the installed
    /// systemd-boot binary. Requires the ESP to be a mounted block
    /// device and `efibootmgr` + `lsblk` on PATH.
    fn register_nvram_entry(&self) -> Result<(), Box<dyn Error>> {
        let mounts = std::fs::read_to_string("/proc/mounts")?;
        let esp_canon = std::fs::canonicalize(&self.esp_path)
            .unwrap_or_else(|_| std::path::PathBuf::from(&self.esp_path));
        let mut source: Option<String> = None;
        for line in mounts.lines() {
            let mut f = line.split_whitespace();
            let (dev, mp) = (f.next().unwrap_or(""), f.next().unwrap_or(""));
            let mp_path =
                std::fs::canonicalize(mp).unwrap_or_else(|_| std::path::PathBuf::from(mp));
            if mp_path == esp_canon {
                source = Some(dev.to_string());
                break;
            }
        }
        let dev =
            source.ok_or_else(|| format!("ESP {} is not a mounted filesystem", self.esp_path))?;
        if !dev.starts_with("/dev/") {
            return Err(format!("ESP source {dev} is not a block device").into());
        }
        // Resolve partition number and parent disk via lsblk.
        let out = std::process::Command::new("lsblk")
            .args(["-no", "PKNAME,PARTN", &dev])
            .output()?;
        if !out.status.success() {
            return Err(format!(
                "lsblk failed for {dev}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )
            .into());
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let mut it = text.split_whitespace();
        let (pkname, partn) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
        if pkname.is_empty() || partn.is_empty() {
            return Err(format!("{dev} is not a partition; cannot create NVRAM entry").into());
        }
        run_cmd(
            "efibootmgr",
            &[
                "-c",
                "-d",
                &format!("/dev/{pkname}"),
                "-p",
                partn,
                "-L",
                "SigmaOS",
                "-l",
                r"\EFI\systemd\systemd-bootx64.efi",
            ],
        )
    }

    fn entry_conf_name(kernel_version: &str) -> String {
        let safe: String = kernel_version
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        format!("sigmaos-{safe}.conf")
    }

    fn parse_entry_conf(text: &str, id: String) -> BootEntry {
        let mut title = String::new();
        let mut loader = String::new();
        let mut options = Vec::new();
        for line in text.lines() {
            let t = line.trim_start();
            for (key, slot) in [("title", &mut title), ("linux", &mut loader)] {
                if let Some(rest) = t.strip_prefix(key) {
                    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                        *slot = rest.trim().to_string();
                    }
                }
            }
            if let Some(rest) = t.strip_prefix("options") {
                if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                    options = rest.split_whitespace().map(str::to_string).collect();
                }
            }
        }
        BootEntry {
            id,
            title,
            loader,
            options,
        }
    }
}

/// Implement Bootloader trait for Systemd-boot
impl Bootloader for SystemdBoot {
    fn install(&self) -> Result<(), Box<dyn Error>> {
        let bin = Self::sd_boot_binary()?;
        self.install_files(&bin)?;
        if std::env::var_os("SIGMAOS_BOOTLOADER_SKIP_NVRAM").is_none() {
            self.register_nvram_entry()?;
        }
        Ok(())
    }

    fn uninstall(&self) -> Result<(), Box<dyn Error>> {
        use std::fs;
        let esp = std::path::Path::new(&self.esp_path);
        for p in [
            esp.join("EFI/systemd"),
            esp.join("EFI/BOOT/BOOTX64.EFI"),
            self.loader_dir(),
        ] {
            if p.exists() {
                if p.is_dir() {
                    fs::remove_dir_all(&p)?;
                } else {
                    fs::remove_file(&p)?;
                }
            }
        }
        Ok(())
    }

    fn add_kernel_entry(
        &self,
        kernel_version: &str,
        kernel_path: &str,
        initrd_path: &str,
    ) -> Result<(), Box<dyn Error>> {
        use std::fs;
        validate_kernel_entry(kernel_version, kernel_path, initrd_path)?;
        let dir = self.entries_dir();
        fs::create_dir_all(&dir)?;
        let conf = dir.join(Self::entry_conf_name(kernel_version));
        let body = format!(
            "title   SigmaOS {kernel_version}\nlinux   {kernel_path}\ninitrd  {initrd_path}\n"
        );
        fs::write(&conf, body)?;
        Ok(())
    }

    fn remove_kernel_entry(&self, kernel_version: &str) -> Result<(), Box<dyn Error>> {
        use std::fs;
        validate_kernel_version(kernel_version)?;
        let dir = self.entries_dir();
        if !dir.is_dir() {
            return Err(format!("no entries dir at {}", dir.display()).into());
        }
        let entry = dir.join(format!("sigmaos-{kernel_version}.conf"));
        fs::remove_file(entry)?;
        Ok(())
    }

    fn set_default_entry(&self, entry_id: &str) -> Result<(), Box<dyn Error>> {
        use std::fs;
        validate_entry_id(entry_id)?;
        let conf = self.loader_dir().join("loader.conf");
        let mut text = if conf.exists() {
            fs::read_to_string(&conf)?
        } else {
            "timeout 3\n".to_string()
        };
        let newline = format!("default {entry_id}");
        if let Some(pos) = text.find("default ") {
            let end = text[pos..]
                .find('\n')
                .map(|i| pos + i + 1)
                .unwrap_or(text.len());
            text.replace_range(pos..end, &format!("{newline}\n"));
        } else {
            text.push_str(&newline);
            text.push('\n');
        }
        if !self.loader_dir().exists() {
            fs::create_dir_all(self.loader_dir())?;
        }
        fs::write(&conf, text)?;
        Ok(())
    }

    fn list_entries(&self) -> Result<Vec<BootEntry>, Box<dyn Error>> {
        use std::fs;
        let dir = self.entries_dir();
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for ent in fs::read_dir(&dir)? {
            let ent = ent?;
            let name = ent.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".conf") {
                continue;
            }
            let text = fs::read_to_string(ent.path())?;
            let id = name.trim_end_matches(".conf").to_string();
            out.push(Self::parse_entry_conf(&text, id));
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(out)
    }

    /// systemd-boot has no software toggle for Secure Boot — the state
    /// is owned by firmware setup mode and enrolled keys. Report the
    /// real state and refuse to pretend a change happened.
    fn enable_secure_boot(&self) -> Result<(), Box<dyn Error>> {
        secure_boot_unsupported("systemd-boot")
    }

    fn disable_secure_boot(&self) -> Result<(), Box<dyn Error>> {
        secure_boot_unsupported("systemd-boot")
    }
}

/// GRUB implementation
pub struct Grub {
    install_device: String,
}

/// Root directory holding grub.cfg (`/boot/grub` or a test dir).
fn grub_dir() -> std::path::PathBuf {
    std::env::var("SIGMAOS_GRUB_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("/boot/grub"))
}

/// etc dir holding `default/grub` and `grub.d/` (`/etc` or a test dir).
fn grub_etc() -> std::path::PathBuf {
    std::env::var("SIGMAOS_GRUB_ETC")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("/etc"))
}

/// Path to the grub-mkconfig binary.
fn grub_mkconfig() -> String {
    std::env::var("SIGMAOS_GRUB_MKCONFIG").unwrap_or_else(|_| "grub-mkconfig".to_string())
}

/// Run a command, returning stderr text on non-zero exit.
fn run_cmd(cmd: &str, args: &[&str]) -> Result<(), Box<dyn Error>> {
    let out = std::process::Command::new(cmd).args(args).output()?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{cmd} {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )
        .into())
    }
}

/// Regenerate grub.cfg from the current configuration.
fn regen_grub_cfg() -> Result<(), Box<dyn Error>> {
    let mk = grub_mkconfig();
    let cfg = grub_dir().join("grub.cfg");
    run_cmd(&mk, &["-o", &cfg.to_string_lossy()])
}

/// Path of the user-custom menuentries file.
fn grub_custom() -> std::path::PathBuf {
    grub_etc().join("grub.d/40_custom")
}

/// Path of the GRUB defaults file.
fn grub_defaults() -> std::path::PathBuf {
    grub_etc().join("default/grub")
}

/// Remove `menuentry` blocks whose quoted title exactly matches `needle`.
fn filter_menuentries(text: &str, needle: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut skip = false;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("menuentry ") || t.starts_with("submenu ") {
            skip = menuentry_title(t).is_some_and(|title| title == needle);
        }
        if !skip {
            out.push_str(line);
            out.push('\n');
        }
        if skip && t == "}" {
            skip = false;
        }
    }
    out
}

fn menuentry_title(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("menuentry ")?;
    let quote = rest.chars().next()?;
    if quote != '\'' && quote != '"' {
        return None;
    }
    let title = &rest[1..];
    let end = title.find(quote)?;
    Some(&title[..end])
}

/// Honest error for Secure Boot operations: firmware-owned state.
fn secure_boot_unsupported(which: &str) -> Result<(), Box<dyn Error>> {
    Err(format!(
        "{which}: Secure Boot state is owned by firmware setup mode and enrolled          keys; it cannot be toggled in software. Use UEFI setup or key enrollment          tooling (e.g. sbctl) instead."
    )
    .into())
}

impl Grub {
    pub fn new(install_device: &str) -> Self {
        Self {
            install_device: install_device.to_string(),
        }
    }

    /// `efi` or `efi:<mount-dir>` selects EFI installation; anything
    /// else is treated as a BIOS target device for grub-install.
    fn is_efi(&self) -> bool {
        self.install_device == "efi" || self.install_device.starts_with("efi:")
    }

    fn efi_dir(&self) -> std::path::PathBuf {
        self.install_device
            .strip_prefix("efi:")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("/boot/efi"))
    }

    /// Add a menuentry for `kernel_version` to 40_custom and regenerate
    /// grub.cfg. Idempotent: an existing entry for the same version is
    /// replaced.
    fn add_menuentry(
        kernel_version: &str,
        kernel_path: &str,
        initrd_path: &str,
    ) -> Result<(), Box<dyn Error>> {
        use std::fs;
        validate_kernel_entry(kernel_version, kernel_path, initrd_path)?;
        let custom = grub_custom();
        if let Some(parent) = custom.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut text = if custom.exists() {
            fs::read_to_string(&custom)?
        } else {
            "#!/bin/sh\nexec tail -n +3 $0\n# custom menuentries\n".to_string()
        };
        let title = format!("SigmaOS {kernel_version}");
        text = filter_menuentries(&text, &title);
        text.push_str(&format!(
            "menuentry \"{title}\" {{\n    linux {kernel_path}\n    initrd {initrd_path}\n}}\n"
        ));
        fs::write(&custom, text)?;
        regen_grub_cfg()
    }

    /// Remove menuentries mentioning `kernel_version` from 40_custom and
    /// regenerate grub.cfg.
    fn remove_menuentry(kernel_version: &str) -> Result<(), Box<dyn Error>> {
        use std::fs;
        validate_kernel_version(kernel_version)?;
        let custom = grub_custom();
        if !custom.exists() {
            return Err(format!("{} does not exist", custom.display()).into());
        }
        let text = fs::read_to_string(&custom)?;
        let filtered = filter_menuentries(&text, &format!("SigmaOS {kernel_version}"));
        if filtered == text {
            return Err(format!("no menuentry for kernel {kernel_version}").into());
        }
        fs::write(&custom, filtered)?;
        regen_grub_cfg()
    }

    /// Set GRUB_DEFAULT in /etc/default/grub and regenerate grub.cfg.
    fn set_grub_default(entry_id: &str) -> Result<(), Box<dyn Error>> {
        use std::fs;
        validate_entry_id(entry_id)?;
        let def = grub_defaults();
        if !def.exists() {
            return Err(format!("{} does not exist", def.display()).into());
        }
        let text = fs::read_to_string(&def)?;
        let line = format!("GRUB_DEFAULT=\"{entry_id}\"");
        let mut out = String::with_capacity(text.len() + line.len() + 1);
        let mut replaced = false;
        for l in text.lines() {
            if l.starts_with("GRUB_DEFAULT=") {
                out.push_str(&line);
                out.push('\n');
                replaced = true;
            } else {
                out.push_str(l);
                out.push('\n');
            }
        }
        if !replaced {
            out.push_str(&line);
            out.push('\n');
        }
        fs::write(&def, out)?;
        regen_grub_cfg()
    }
}

/// Implement Bootloader trait for GRUB
impl Bootloader for Grub {
    fn install(&self) -> Result<(), Box<dyn Error>> {
        use std::fs;
        fs::create_dir_all(grub_dir())?;
        if self.is_efi() {
            let efi = self.efi_dir();
            fs::create_dir_all(&efi)?;
            run_cmd(
                "grub-install",
                &[
                    "--target=x86_64-efi",
                    "--efi-directory",
                    &efi.to_string_lossy(),
                    "--bootloader-id=SigmaOS",
                    "--recheck",
                ],
            )?;
        } else {
            run_cmd(
                "grub-install",
                &[
                    "--boot-directory",
                    &grub_dir().to_string_lossy(),
                    "--recheck",
                    &self.install_device,
                ],
            )?;
        }
        regen_grub_cfg()
    }

    fn uninstall(&self) -> Result<(), Box<dyn Error>> {
        let dir = grub_dir();
        if !dir.exists() {
            return Err(format!("{} does not exist", dir.display()).into());
        }
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }

    fn add_kernel_entry(
        &self,
        kernel_version: &str,
        kernel_path: &str,
        initrd_path: &str,
    ) -> Result<(), Box<dyn Error>> {
        Self::add_menuentry(kernel_version, kernel_path, initrd_path)
    }

    fn remove_kernel_entry(&self, kernel_version: &str) -> Result<(), Box<dyn Error>> {
        Self::remove_menuentry(kernel_version)
    }

    fn set_default_entry(&self, entry_id: &str) -> Result<(), Box<dyn Error>> {
        Self::set_grub_default(entry_id)
    }

    fn list_entries(&self) -> Result<Vec<BootEntry>, Box<dyn Error>> {
        use std::fs;
        let cfg = grub_dir().join("grub.cfg");
        if !cfg.exists() {
            return Ok(Vec::new());
        }
        let text = fs::read_to_string(&cfg)?;
        let mut out = Vec::new();
        for line in text.lines() {
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix("menuentry ") {
                let quote = rest.chars().next().unwrap_or(' ');
                if quote == '\'' || quote == '"' {
                    if let Some(end) = rest[1..].find(quote) {
                        let title = rest[1..1 + end].to_string();
                        out.push(BootEntry {
                            id: title.clone(),
                            title,
                            loader: String::new(),
                            options: Vec::new(),
                        });
                    }
                }
            }
        }
        Ok(out)
    }

    fn enable_secure_boot(&self) -> Result<(), Box<dyn Error>> {
        secure_boot_unsupported("GRUB")
    }

    fn disable_secure_boot(&self) -> Result<(), Box<dyn Error>> {
        secure_boot_unsupported("GRUB")
    }
}

/// Bootloader factory - Factory Pattern
/// Creates appropriate bootloader based on configuration
pub struct BootloaderFactory;

impl BootloaderFactory {
    pub fn create_bootloader(
        bootloader_type: &str,
        config: &str,
    ) -> Result<Box<dyn Bootloader>, BootloaderError> {
        match bootloader_type {
            "systemd-boot" => Ok(Box::new(SystemdBoot::new(config))),
            "grub" => Ok(Box::new(Grub::new(config))),
            other => Err(BootloaderError::InvalidBootloaderType(other.to_string())),
        }
    }
}

/// Bootloader manager - Template Method Pattern
/// Manages bootloader lifecycle with a predefined workflow
pub struct BootloaderManager {
    bootloader: Box<dyn Bootloader>,
}

impl BootloaderManager {
    pub fn new(bootloader: Box<dyn Bootloader>) -> Self {
        Self { bootloader }
    }

    /// Template method - defines the bootloader management workflow
    pub fn manage_bootloader(&self, action: &str) -> Result<(), Box<dyn Error>> {
        self.manage_action(action, &[])
    }

    /// Dispatch a bootloader action with its positional arguments.
    pub fn manage_action(&self, action: &str, args: &[String]) -> Result<(), Box<dyn Error>> {
        match action {
            "install" if args.is_empty() => self.bootloader.install(),
            "uninstall" if args.is_empty() => self.bootloader.uninstall(),
            "list" => {
                require_arg_count(action, args, 0)?;
                let entries = self.bootloader.list_entries()?;
                if entries.is_empty() {
                    println!("No boot entries found.");
                }
                for entry in entries {
                    println!("{}\t{}\t{}", entry.id, entry.title, entry.loader);
                }
                Ok(())
            }
            "add-entry" => {
                require_arg_count(action, args, 3)?;
                self.bootloader
                    .add_kernel_entry(&args[0], &args[1], &args[2])
            }
            "remove-entry" => {
                require_arg_count(action, args, 1)?;
                self.bootloader.remove_kernel_entry(&args[0])
            }
            "set-default" => {
                require_arg_count(action, args, 1)?;
                self.bootloader.set_default_entry(&args[0])
            }
            "enable-secure-boot" if args.is_empty() => self.bootloader.enable_secure_boot(),
            "disable-secure-boot" if args.is_empty() => self.bootloader.disable_secure_boot(),
            _ => Err(format!("unknown action or invalid argument count: {action}").into()),
        }
    }
}

fn require_arg_count(action: &str, args: &[String], expected: usize) -> Result<(), Box<dyn Error>> {
    if args.len() == expected {
        Ok(())
    } else {
        Err(format!(
            "{action} expects {expected} argument(s), received {}",
            args.len()
        )
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_and_select_default_aaa() {
        let mut cfg = BootloaderConfig::new();
        cfg.add_entry(BootEntry {
            id: "0001".into(),
            title: "SigmaOS".into(),
            loader: "/EFI/sigmaos.efi".into(),
            options: vec![],
        })
        .unwrap();
        cfg.set_default("0001");
        assert!(cfg.default_entry().is_some());
    }

    #[test]
    fn test_duplicate_rejected_aaa() {
        let mut cfg = BootloaderConfig::new();
        let e = BootEntry {
            id: "x".into(),
            title: "x".into(),
            loader: "".into(),
            options: vec![],
        };
        cfg.add_entry(e.clone()).unwrap();
        assert!(matches!(
            cfg.add_entry(e),
            Err(BootloaderError::DuplicateEntry(_))
        ));
    }

    #[test]
    fn test_systemd_boot_creation() {
        let systemd_boot = SystemdBoot::new("/boot/efi");
        assert_eq!(systemd_boot.esp_path, "/boot/efi");
    }

    #[test]
    fn test_grub_creation() {
        let grub = Grub::new("/dev/sda");
        assert_eq!(grub.install_device, "/dev/sda");
    }

    #[test]
    fn test_bootloader_factory() {
        let systemd_boot =
            BootloaderFactory::create_bootloader("systemd-boot", "/boot/efi").unwrap();
        let grub = BootloaderFactory::create_bootloader("grub", "/dev/sda").unwrap();

        // Both are Bootloader trait objects - polymorphism.
        // list_entries is side-effect free; install() would touch real
        // ESP/device paths and must not run in tests.
        let _ = systemd_boot.list_entries();
        let _ = grub.list_entries();
    }

    #[test]
    fn test_bootloader_manager() {
        let bootloader = BootloaderFactory::create_bootloader("systemd-boot", "/boot/efi").unwrap();
        let manager = BootloaderManager::new(bootloader);
        let result = manager.manage_bootloader("list");
        assert!(result.is_ok());
    }

    #[test]
    fn test_polymorphism() {
        // Both SystemdBoot and GRUB implement Bootloader trait
        let bootloaders: Vec<Box<dyn Bootloader>> = vec![
            Box::new(SystemdBoot::new("/boot/efi")),
            Box::new(Grub::new("/dev/sda")),
        ];

        // Can use them interchangeably
        for bootloader in bootloaders {
            let _ = bootloader.list_entries();
        }
    }

    fn tmpdir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!(
            "sigmaos-bootloader-test-{}-{}-{:?}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn test_systemd_entries_roundtrip_aaa() {
        let esp = tmpdir("esp");
        let esp_s = esp.to_string_lossy().into_owned();
        let sd = SystemdBoot::new(&esp_s);

        sd.add_kernel_entry("6.1.0", "/boot/vmlinuz-6.1.0", "/boot/initramfs-6.1.0.img")
            .unwrap();
        let entries = sd.list_entries().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, "sigmaos-6.1.0");
        assert_eq!(entries[0].title, "SigmaOS 6.1.0");
        assert_eq!(entries[0].loader, "/boot/vmlinuz-6.1.0");

        sd.set_default_entry("sigmaos-6.1.0").unwrap();
        let conf = std::fs::read_to_string(esp.join("loader/loader.conf")).unwrap();
        assert!(conf.contains("default sigmaos-6.1.0"));

        sd.remove_kernel_entry("6.1.0").unwrap();
        assert!(sd.list_entries().unwrap().is_empty());
        assert!(sd.remove_kernel_entry("6.1.0").is_err());
    }

    #[test]
    fn test_systemd_install_files_aaa() {
        let esp = tmpdir("esp-install");
        let bin = tmpdir("fake-efi").join("systemd-bootx64.efi");
        std::fs::write(&bin, b"fake efi").unwrap();
        let sd = SystemdBoot::new(&esp.to_string_lossy());
        sd.install_files(&bin).unwrap();
        assert!(esp.join("EFI/systemd/systemd-bootx64.efi").is_file());
        assert!(esp.join("EFI/BOOT/BOOTX64.EFI").is_file());
        assert!(esp.join("loader/loader.conf").is_file());
        assert!(esp.join("loader/entries").is_dir());
        // uninstall removes what install created
        let _ = sd.uninstall();
        assert!(!esp.join("EFI/systemd").exists());
        assert!(!esp.join("loader").exists());
    }

    /// Single test for all GRUB paths: env vars are process-global so
    /// they must be set once and exercised sequentially.
    #[test]
    fn test_grub_roundtrip_aaa() {
        let root = tmpdir("grub");
        let gdir = root.join("grub");
        let etc = root.join("etc");
        std::fs::create_dir_all(etc.join("grub.d")).unwrap();
        std::fs::create_dir_all(etc.join("default")).unwrap();
        std::fs::create_dir_all(&gdir).unwrap();
        std::fs::write(etc.join("default/grub"), "GRUB_DEFAULT=0\nGRUB_TIMEOUT=5\n").unwrap();

        // fake grub-mkconfig: writes a grub.cfg with two menuentries
        let mk = root.join("fake-mkconfig.sh");
        std::fs::write(
            &mk,
            "#!/bin/sh\nout=\"\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"-o\" ]; then shift; out=\"$1\"; fi\n  shift\ndone\nprintf \"menuentry 'SigmaOS 6.1' --class gnu-linux {\\n}\\nmenuentry 'Other OS' {\\n}\\n\" > \"$out\"\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&mk, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        std::env::set_var("SIGMAOS_GRUB_DIR", &gdir);
        std::env::set_var("SIGMAOS_GRUB_ETC", &etc);
        std::env::set_var("SIGMAOS_GRUB_MKCONFIG", &mk);

        let grub = Grub::new("efi:/nonexistent-esp");

        grub.add_kernel_entry("6.1.0", "/boot/vmlinuz-6.1.0", "/boot/initramfs.img")
            .unwrap();
        let custom = std::fs::read_to_string(etc.join("grub.d/40_custom")).unwrap();
        assert_eq!(custom.matches("menuentry \"SigmaOS 6.1.0\"").count(), 1);
        // idempotent: adding again does not duplicate
        grub.add_kernel_entry("6.1.0", "/boot/vmlinuz-6.1.0", "/boot/initramfs.img")
            .unwrap();
        let custom = std::fs::read_to_string(etc.join("grub.d/40_custom")).unwrap();
        assert_eq!(custom.matches("menuentry \"SigmaOS 6.1.0\"").count(), 1);

        grub.set_default_entry("SigmaOS 6.1.0").unwrap();
        let defs = std::fs::read_to_string(etc.join("default/grub")).unwrap();
        assert!(defs.contains("GRUB_DEFAULT=\"SigmaOS 6.1.0\""));

        let entries = grub.list_entries().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].title, "SigmaOS 6.1");

        grub.remove_kernel_entry("6.1.0").unwrap();
        let custom = std::fs::read_to_string(etc.join("grub.d/40_custom")).unwrap();
        assert!(!custom.contains("SigmaOS 6.1.0"));
        assert!(grub.remove_kernel_entry("6.1.0").is_err());

        std::env::remove_var("SIGMAOS_GRUB_DIR");
        std::env::remove_var("SIGMAOS_GRUB_ETC");
        std::env::remove_var("SIGMAOS_GRUB_MKCONFIG");
    }

    #[test]
    fn test_secure_boot_is_honest_error_aaa() {
        let sd = SystemdBoot::new("/tmp/esp");
        let e = sd.enable_secure_boot().unwrap_err();
        assert!(e.to_string().contains("firmware"));
        let g = Grub::new("/dev/sda");
        assert!(g.disable_secure_boot().is_err());
    }
}
