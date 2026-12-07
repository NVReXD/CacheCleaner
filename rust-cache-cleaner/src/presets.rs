use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PresetCategory {
    System,
    Browsers,
    GpuShaders,
    AppsAndDev,
    PrivacyTraces,
}

impl PresetCategory {
    pub const ALL: [Self; 5] = [
        Self::System,
        Self::Browsers,
        Self::GpuShaders,
        Self::AppsAndDev,
        Self::PrivacyTraces,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Browsers => "Browsers",
            Self::GpuShaders => "GPU & Shader Caches",
            Self::AppsAndDev => "Apps & Developer Caches",
            Self::PrivacyTraces => "Privacy & Execution Traces (Opt-in)",
        }
    }
}

#[derive(Clone)]
pub struct CleanPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub category: PresetCategory,
    pub requires_admin: bool,
    pub default_enabled: bool,
    pub targets: Vec<CleanTarget>,
}

#[derive(Clone)]
pub struct CleanTarget {
    pub paths: Vec<PathBuf>,
    pub file_extensions: Vec<&'static str>,
    pub file_prefixes: Vec<&'static str>,
}

impl CleanTarget {
    fn dirs(paths: Vec<PathBuf>) -> Self {
        Self {
            paths,
            file_extensions: Vec::new(),
            file_prefixes: Vec::new(),
        }
    }
}

impl CleanPreset {
    fn new(
        id: &'static str,
        name: &'static str,
        category: PresetCategory,
        requires_admin: bool,
        default_enabled: bool,
        target: CleanTarget,
    ) -> Self {
        Self {
            id,
            name,
            category,
            requires_admin,
            default_enabled,
            targets: vec![target],
        }
    }
}

pub fn build_presets() -> Vec<CleanPreset> {
    vec![
        // System
        CleanPreset::new(
            "user_temp",
            "User Temp (%TEMP% / LocalAppData\\Temp)",
            PresetCategory::System,
            false,
            true,
            user_temp_target(),
        ),
        CleanPreset::new(
            "windows_temp",
            "Windows Temp (C:\\Windows\\Temp)",
            PresetCategory::System,
            true,
            true,
            CleanTarget::dirs(vec![windows_dir().join("Temp")]),
        ),
        CleanPreset::new(
            "crash_dumps",
            "Crash Dumps (Local, Minidump, MEMORY.DMP)",
            PresetCategory::System,
            true,
            true,
            CleanTarget::dirs(vec![
                local_app_data_dir().join("CrashDumps"),
                windows_dir().join("Minidump"),
                windows_dir().join("MEMORY.DMP"),
            ]),
        ),
        CleanPreset::new(
            "windows_error_reports",
            "Windows Error Reports (WER)",
            PresetCategory::System,
            true,
            true,
            CleanTarget::dirs(vec![
                program_data_dir().join(r"Microsoft\Windows\WER\ReportQueue"),
                program_data_dir().join(r"Microsoft\Windows\WER\ReportArchive"),
            ]),
        ),
        CleanPreset::new(
            "windows_update_cache",
            "Windows Update Cache (SoftwareDistribution\\Download)",
            PresetCategory::System,
            true,
            true,
            CleanTarget::dirs(vec![windows_dir().join(r"SoftwareDistribution\Download")]),
        ),
        CleanPreset::new(
            "delivery_optimization",
            "Delivery Optimization Cache",
            PresetCategory::System,
            true,
            false,
            CleanTarget::dirs(vec![
                windows_dir().join(r"SoftwareDistribution\DeliveryOptimization\Cache"),
            ]),
        ),
        CleanPreset::new(
            "thumbnail_cache",
            "Windows Explorer Thumbnail Cache",
            PresetCategory::System,
            false,
            false,
            CleanTarget {
                paths: vec![local_app_data_dir().join(r"Microsoft\Windows\Explorer")],
                file_extensions: vec!["db"],
                file_prefixes: vec!["thumbcache_", "iconcache_"],
            },
        ),
        CleanPreset::new(
            "old_cache_files",
            "Old Temp/Log Files (*.old, *.bak, *.tmp, *.etl)",
            PresetCategory::System,
            false,
            true,
            old_cache_files_target(),
        ),
        // Browsers
        CleanPreset::new(
            "edge_cache",
            "Microsoft Edge Cache",
            PresetCategory::Browsers,
            false,
            true,
            CleanTarget::dirs(chromium_cache_paths(
                local_app_data_dir().join(r"Microsoft\Edge\User Data"),
            )),
        ),
        CleanPreset::new(
            "chrome_cache",
            "Google Chrome Cache",
            PresetCategory::Browsers,
            false,
            true,
            CleanTarget::dirs(chromium_cache_paths(
                local_app_data_dir().join(r"Google\Chrome\User Data"),
            )),
        ),
        CleanPreset::new(
            "firefox_cache",
            "Mozilla Firefox Cache",
            PresetCategory::Browsers,
            false,
            true,
            CleanTarget::dirs(firefox_cache_paths()),
        ),
        // GPU & Shader Caches
        CleanPreset::new(
            "directx_shader_cache",
            "DirectX Shader Caches (D3DSCache, DXCache)",
            PresetCategory::GpuShaders,
            false,
            true,
            CleanTarget::dirs(vec![
                local_app_data_dir().join("D3DSCache"),
                local_app_data_dir().join("DXCache"),
            ]),
        ),
        CleanPreset::new(
            "nvidia_shader_cache",
            "NVIDIA Shader Caches",
            PresetCategory::GpuShaders,
            false,
            true,
            CleanTarget::dirs(vec![
                local_app_data_dir().join(r"NVIDIA\DXCache"),
                local_app_data_dir().join(r"NVIDIA\GLCache"),
                local_app_data_dir().join(r"NVIDIA Corporation\NV_Cache"),
                program_data_dir().join(r"NVIDIA Corporation\NV_Cache"),
            ]),
        ),
        CleanPreset::new(
            "amd_intel_shader_cache",
            "AMD & Intel Shader Caches",
            PresetCategory::GpuShaders,
            false,
            true,
            CleanTarget::dirs(vec![
                local_app_data_dir().join(r"AMD\DxCache"),
                local_app_data_dir().join(r"AMD\GLCache"),
                local_app_data_dir().join(r"AMD\VkCache"),
                local_app_data_dir().join(r"Intel\ShaderCache"),
            ]),
        ),
        // Apps & Developer Caches (opt-in by default)
        CleanPreset::new(
            "discord_cache",
            "Discord Cache",
            PresetCategory::AppsAndDev,
            false,
            false,
            CleanTarget::dirs(vec![
                roaming_app_data_dir().join(r"discord\Cache"),
                roaming_app_data_dir().join(r"discord\Code Cache"),
                roaming_app_data_dir().join(r"discord\GPUCache"),
            ]),
        ),
        CleanPreset::new(
            "vscode_cache",
            "VS Code Cache",
            PresetCategory::AppsAndDev,
            false,
            false,
            CleanTarget::dirs(vec![
                roaming_app_data_dir().join(r"Code\Cache"),
                roaming_app_data_dir().join(r"Code\CachedData"),
                roaming_app_data_dir().join(r"Code\GPUCache"),
            ]),
        ),
        CleanPreset::new(
            "dev_package_caches",
            "Dev Package Caches (npm, pip, uv, Cargo registry cache)",
            PresetCategory::AppsAndDev,
            false,
            false,
            CleanTarget::dirs(vec![
                local_app_data_dir().join("npm-cache"),
                roaming_app_data_dir().join("npm-cache"),
                local_app_data_dir().join(r"pip\Cache"),
                local_app_data_dir().join(r"uv\cache"),
                user_profile_dir().join(r".cargo\registry\cache"),
            ]),
        ),
        // Privacy & Execution Traces (opt-in by default)
        CleanPreset::new(
            "windows_prefetch",
            "Windows Prefetch (*.pf)",
            PresetCategory::PrivacyTraces,
            true,
            false,
            CleanTarget {
                paths: vec![windows_dir().join("Prefetch")],
                file_extensions: vec!["pf"],
                file_prefixes: Vec::new(),
            },
        ),
        CleanPreset::new(
            "recent_files",
            "Recent Files & Jump Lists",
            PresetCategory::PrivacyTraces,
            false,
            false,
            CleanTarget {
                paths: vec![roaming_app_data_dir().join(r"Microsoft\Windows\Recent")],
                file_extensions: vec![
                    "lnk",
                    "automaticdestinations-ms",
                    "customdestinations-ms",
                ],
                file_prefixes: Vec::new(),
            },
        ),
    ]
}

pub fn local_app_data_dir() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Default\AppData\Local"))
}

fn roaming_app_data_dir() -> PathBuf {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Default\AppData\Roaming"))
}

fn user_profile_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Default"))
}

fn windows_dir() -> PathBuf {
    env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

fn program_data_dir() -> PathBuf {
    env::var_os("PROGRAMDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
}

fn user_temp_target() -> CleanTarget {
    let paths = deduplicate_paths(vec![env::temp_dir(), local_app_data_dir().join("Temp")]);
    CleanTarget::dirs(paths)
}

fn old_cache_files_target() -> CleanTarget {
    let mut paths = vec![
        env::temp_dir(),
        local_app_data_dir().join("Temp"),
        windows_dir().join("Temp"),
        local_app_data_dir().join("CrashDumps"),
        program_data_dir().join(r"Microsoft\Windows\WER"),
    ];
    paths = deduplicate_paths(paths);

    CleanTarget {
        paths,
        file_extensions: vec!["old", "bak", "tmp", "etl"],
        file_prefixes: Vec::new(),
    }
}

fn chromium_cache_paths(user_data: PathBuf) -> Vec<PathBuf> {
    let mut paths = Vec::new();

    if user_data.is_dir() {
        if let Ok(entries) = fs::read_dir(&user_data) {
            for entry in entries.flatten() {
                let profile = entry.path();
                if !profile.is_dir() {
                    continue;
                }
                let Some(name) = profile.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if name == "Default" || name.starts_with("Profile ") || name == "Guest Profile" {
                    paths.push(profile.join("Cache"));
                    paths.push(profile.join("Code Cache"));
                    paths.push(profile.join("GPUCache"));
                    paths.push(profile.join("DawnCache"));
                }
            }
        }
    }

    paths
}

fn firefox_cache_paths() -> Vec<PathBuf> {
    let profiles_root = local_app_data_dir().join(r"Mozilla\Firefox\Profiles");
    let mut paths = Vec::new();

    if let Ok(entries) = fs::read_dir(profiles_root) {
        for entry in entries.flatten() {
            let profile = entry.path();
            if profile.is_dir() {
                paths.push(profile.join("cache2"));
                paths.push(profile.join("startupCache"));
            }
        }
    }

    paths
}

pub fn deduplicate_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut unique = Vec::new();

    for path in paths {
        let key = normalize_path_key(&path);
        if seen.insert(key) {
            unique.push(path);
        }
    }

    unique
}

fn normalize_path_key(path: &Path) -> String {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    canonical
        .to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_ascii_lowercase()
}
