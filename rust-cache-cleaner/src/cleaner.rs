use crate::presets::{CleanPreset, CleanTarget};
use crate::win32::is_reparse_point;
use crossbeam_channel::Sender;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunMode {
    Analyze,
    Clean,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct CleanStats {
    pub files_affected: usize,
    pub bytes_affected: u64,
    pub skipped: usize,
}

impl CleanStats {
    pub fn add(&mut self, other: Self) {
        self.files_affected += other.files_affected;
        self.bytes_affected += other.bytes_affected;
        self.skipped += other.skipped;
    }
}

pub enum WorkerMessage {
    Log(String),
    Progress {
        index: usize,
        total: usize,
        preset_name: &'static str,
    },
    PresetStats {
        preset_id: &'static str,
        stats: CleanStats,
    },
    Finished {
        mode: RunMode,
        stats: CleanStats,
        cancelled: bool,
    },
}

#[derive(Clone, Copy)]
pub struct CleanOptions {
    pub mode: RunMode,
    pub min_age: Option<Duration>,
}

pub fn run_presets(
    presets: Vec<CleanPreset>,
    options: CleanOptions,
    cancel: Arc<AtomicBool>,
    tx: Sender<WorkerMessage>,
    repaint: impl Fn() + Send + Sync,
) {
    let total = presets.len();
    let mut overall = CleanStats::default();

    for (index, preset) in presets.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            let _ = tx.send(WorkerMessage::Finished {
                mode: options.mode,
                stats: overall,
                cancelled: true,
            });
            repaint();
            return;
        }

        let _ = tx.send(WorkerMessage::Progress {
            index: index + 1,
            total,
            preset_name: preset.name,
        });
        let action_verb = match options.mode {
            RunMode::Analyze => "Scanning",
            RunMode::Clean => "Cleaning",
        };
        let _ = tx.send(WorkerMessage::Log(format!("{action_verb}: {}", preset.name)));
        repaint();

        let mut preset_stats = CleanStats::default();
        for target in &preset.targets {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            preset_stats.add(process_target(target, options, &cancel, &tx));
        }

        overall.add(preset_stats);
        let _ = tx.send(WorkerMessage::PresetStats {
            preset_id: preset.id,
            stats: preset_stats,
        });
        repaint();
    }

    let cancelled = cancel.load(Ordering::Relaxed);
    let _ = tx.send(WorkerMessage::Finished {
        mode: options.mode,
        stats: overall,
        cancelled,
    });
    repaint();
}

pub fn process_target(
    target: &CleanTarget,
    options: CleanOptions,
    cancel: &AtomicBool,
    tx: &Sender<WorkerMessage>,
) -> CleanStats {
    let mut stats = CleanStats::default();

    for path in &target.paths {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        stats.add(process_root_path(path, target, options, cancel, tx));
    }

    stats
}

fn process_root_path(
    path: &Path,
    target: &CleanTarget,
    options: CleanOptions,
    cancel: &AtomicBool,
    tx: &Sender<WorkerMessage>,
) -> CleanStats {
    let mut stats = CleanStats::default();

    let Ok(meta) = fs::symlink_metadata(path) else {
        return stats;
    };

    if is_reparse_point(&meta) {
        let _ = tx.send(WorkerMessage::Log(format!(
            "  Skipped symlink/junction: {}",
            path.display()
        )));
        stats.skipped += 1;
        return stats;
    }

    if meta.is_file() {
        if matches_filter(path, &meta, target, options.min_age) {
            handle_file(path, meta.len(), options.mode, &mut stats, tx);
        }
        return stats;
    }

    if meta.is_dir() {
        process_directory(path, target, options, false, cancel, &mut stats, tx);
    }

    stats
}

fn process_directory(
    dir: &Path,
    target: &CleanTarget,
    options: CleanOptions,
    remove_self_if_empty: bool,
    cancel: &AtomicBool,
    stats: &mut CleanStats,
    tx: &Sender<WorkerMessage>,
) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            let _ = tx.send(WorkerMessage::Log(format!(
                "  Cannot read {}: {error}",
                dir.display()
            )));
            stats.skipped += 1;
            return;
        }
    };

    let mut had_skipped_child = false;

    for entry in entries {
        if cancel.load(Ordering::Relaxed) {
            return;
        }

        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                let _ = tx.send(WorkerMessage::Log(format!(
                    "  Entry skipped in {}: {error}",
                    dir.display()
                )));
                stats.skipped += 1;
                had_skipped_child = true;
                continue;
            }
        };

        let path = entry.path();
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(error) => {
                let _ = tx.send(WorkerMessage::Log(format!(
                    "  Metadata skipped {}: {error}",
                    path.display()
                )));
                stats.skipped += 1;
                had_skipped_child = true;
                continue;
            }
        };

        if is_reparse_point(&meta) {
            stats.skipped += 1;
            had_skipped_child = true;
            continue;
        }

        if meta.is_dir() {
            let allow_remove_subdir =
                target.file_extensions.is_empty() && target.file_prefixes.is_empty();
            let before_skipped = stats.skipped;
            process_directory(
                &path,
                target,
                options,
                allow_remove_subdir,
                cancel,
                stats,
                tx,
            );
            if stats.skipped > before_skipped {
                had_skipped_child = true;
            }
        } else if meta.is_file() {
            if matches_filter(&path, &meta, target, options.min_age) {
                let before_skipped = stats.skipped;
                handle_file(&path, meta.len(), options.mode, stats, tx);
                if stats.skipped > before_skipped {
                    had_skipped_child = true;
                }
            } else {
                had_skipped_child = true;
            }
        }
    }

    if options.mode == RunMode::Clean && remove_self_if_empty && !had_skipped_child {
        clear_readonly(dir);
        let _ = fs::remove_dir(dir);
    }
}

fn handle_file(
    path: &Path,
    len: u64,
    mode: RunMode,
    stats: &mut CleanStats,
    tx: &Sender<WorkerMessage>,
) {
    match mode {
        RunMode::Analyze => {
            stats.files_affected += 1;
            stats.bytes_affected += len;
        }
        RunMode::Clean => {
            clear_readonly(path);
            match fs::remove_file(path) {
                Ok(()) => {
                    stats.files_affected += 1;
                    stats.bytes_affected += len;
                }
                Err(error) => {
                    stats.skipped += 1;
                    if stats.skipped <= 50 {
                        let _ = tx.send(WorkerMessage::Log(format!(
                            "  Skipped: {} - {error}",
                            path.display()
                        )));
                    }
                }
            }
        }
    }
}

pub fn matches_filter(
    path: &Path,
    meta: &fs::Metadata,
    target: &CleanTarget,
    min_age: Option<Duration>,
) -> bool {
    if !target.file_extensions.is_empty() && !matches_extension(path, &target.file_extensions) {
        return false;
    }

    if !target.file_prefixes.is_empty() && !matches_prefix(path, &target.file_prefixes) {
        return false;
    }

    if let Some(min_age) = min_age {
        if !is_older_than(meta, min_age) {
            return false;
        }
    }

    true
}

fn matches_extension(path: &Path, extensions: &[&'static str]) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    extensions.iter().any(|candidate| *candidate == lower)
}

fn matches_prefix(path: &Path, prefixes: &[&'static str]) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    prefixes.iter().any(|prefix| lower.starts_with(prefix))
}

fn is_older_than(meta: &fs::Metadata, min_age: Duration) -> bool {
    let Ok(modified) = meta.modified() else {
        return false;
    };
    let Ok(elapsed) = SystemTime::now().duration_since(modified) else {
        return false;
    };
    elapsed >= min_age
}

fn clear_readonly(path: &Path) {
    if let Ok(metadata) = fs::metadata(path) {
        let mut permissions = metadata.permissions();
        if permissions.readonly() {
            permissions.set_readonly(false);
            let _ = fs::set_permissions(path, permissions);
        }
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;

    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam_channel::unbounded;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempTestDir {
        path: PathBuf,
    }

    impl TempTestDir {
        fn new(name: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!("cachecleaner_test_{name}_{unique}"));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn analyze_and_clean_counts_bytes_and_respects_extensions() {
        let dir = TempTestDir::new("ext");
        let sub = dir.path.join("sub");
        fs::create_dir_all(&sub).unwrap();
        fs::write(dir.path.join("a.tmp"), b"12345").unwrap();
        fs::write(sub.join("b.log"), b"1234567890").unwrap();
        fs::write(sub.join("c.OLD"), b"123").unwrap();

        let target = CleanTarget {
            paths: vec![dir.path.clone()],
            file_extensions: vec!["tmp", "old"],
            file_prefixes: Vec::new(),
        };

        let (tx, _rx) = unbounded();
        let cancel = AtomicBool::new(false);

        let scan_stats = process_target(
            &target,
            CleanOptions {
                mode: RunMode::Analyze,
                min_age: None,
            },
            &cancel,
            &tx,
        );
        assert_eq!(scan_stats.files_affected, 2);
        assert_eq!(scan_stats.bytes_affected, 8);
        assert!(dir.path.join("a.tmp").exists());

        let clean_stats = process_target(
            &target,
            CleanOptions {
                mode: RunMode::Clean,
                min_age: None,
            },
            &cancel,
            &tx,
        );
        assert_eq!(clean_stats.files_affected, 2);
        assert_eq!(clean_stats.bytes_affected, 8);
        assert!(!dir.path.join("a.tmp").exists());
        assert!(!sub.join("c.OLD").exists());
        assert!(sub.join("b.log").exists());
    }

    #[test]
    fn clean_removes_empty_subdirs_but_keeps_root() {
        let dir = TempTestDir::new("subdirs");
        let nested = dir.path.join("nested").join("deep");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("cache.bin"), b"abcdef").unwrap();

        let target = CleanTarget {
            paths: vec![dir.path.clone()],
            file_extensions: Vec::new(),
            file_prefixes: Vec::new(),
        };

        let (tx, _rx) = unbounded();
        let cancel = AtomicBool::new(false);
        let stats = process_target(
            &target,
            CleanOptions {
                mode: RunMode::Clean,
                min_age: None,
            },
            &cancel,
            &tx,
        );

        assert_eq!(stats.files_affected, 1);
        assert_eq!(stats.bytes_affected, 6);
        assert!(dir.path.exists());
        assert!(!dir.path.join("nested").exists());
    }

    #[test]
    fn min_age_skips_fresh_files() {
        let dir = TempTestDir::new("age");
        fs::write(dir.path.join("fresh.tmp"), b"1234").unwrap();

        let target = CleanTarget {
            paths: vec![dir.path.clone()],
            file_extensions: Vec::new(),
            file_prefixes: Vec::new(),
        };

        let (tx, _rx) = unbounded();
        let cancel = AtomicBool::new(false);
        let stats = process_target(
            &target,
            CleanOptions {
                mode: RunMode::Clean,
                min_age: Some(Duration::from_secs(3600)),
            },
            &cancel,
            &tx,
        );

        assert_eq!(stats.files_affected, 0);
        assert!(dir.path.join("fresh.tmp").exists());
    }

    #[test]
    fn format_bytes_renders_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }
}
