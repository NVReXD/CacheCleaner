use crate::cleaner::{
    CleanOptions, CleanStats, RunMode, WorkerMessage, format_bytes, run_presets,
};
use crate::presets::{CleanPreset, PresetCategory, build_presets};
use crate::settings::{AppSettings, SettingsService, build_selected_state};
use crate::win32::{is_running_as_admin, local_hms, restart_as_admin, set_autostart};
use crossbeam_channel::{Receiver, unbounded};
use eframe::egui;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

const MAX_LOG_LINES: usize = 1500;

pub struct CacheCleanerApp {
    presets: Vec<CleanPreset>,
    selected: Vec<bool>,
    preset_stats: HashMap<&'static str, CleanStats>,
    log_lines: VecDeque<String>,
    settings_service: SettingsService,
    settings: AppSettings,
    is_admin: bool,
    worker_rx: Option<Receiver<WorkerMessage>>,
    cancel_flag: Option<Arc<AtomicBool>>,
    running_mode: Option<RunMode>,
    progress: Option<(usize, usize, &'static str)>,
    last_summary: Option<String>,
    auto_clean_requested: bool,
    auto_clean_started: bool,
    close_when_done: bool,
}

impl CacheCleanerApp {
    pub fn new(args: Vec<String>) -> Self {
        let settings_service = SettingsService::new();
        let settings = settings_service.load();
        let presets = build_presets();
        let selected = build_selected_state(&presets, &settings.selected_preset_ids);
        let auto_clean_requested = args
            .iter()
            .any(|arg| arg.eq_ignore_ascii_case("--autoclean"));
        let is_admin = is_running_as_admin();

        let mut app = Self {
            presets,
            selected,
            preset_stats: HashMap::new(),
            log_lines: VecDeque::new(),
            settings_service,
            settings,
            is_admin,
            worker_rx: None,
            cancel_flag: None,
            running_mode: None,
            progress: None,
            last_summary: None,
            auto_clean_requested,
            auto_clean_started: false,
            close_when_done: false,
        };

        if !is_admin {
            app.log("Tip: run as Administrator for Windows Temp, WER, and Windows Update caches.");
        }

        app
    }

    fn is_busy(&self) -> bool {
        self.running_mode.is_some()
    }

    fn log(&mut self, message: impl Into<String>) {
        if self.log_lines.len() >= MAX_LOG_LINES {
            self.log_lines.pop_front();
        }
        let line = format!("[{}] {}", local_hms(), message.into());
        self.log_lines.push_back(line);
    }

    fn sync_settings_from_ui(&mut self) {
        let ids = self
            .presets
            .iter()
            .zip(self.selected.iter())
            .filter_map(|(preset, checked)| checked.then(|| preset.id.to_string()))
            .collect();
        self.settings.selected_preset_ids = Some(ids);
    }

    fn save_settings(&mut self) {
        self.sync_settings_from_ui();
        if let Err(error) = self.settings_service.save(&self.settings) {
            self.log(format!("Settings save skipped: {error}"));
        }
    }

    fn selected_presets(&self) -> Vec<CleanPreset> {
        self.presets
            .iter()
            .zip(self.selected.iter())
            .filter_map(|(preset, checked)| checked.then_some(preset.clone()))
            .collect()
    }

    fn begin_run(&mut self, ctx: &egui::Context, mode: RunMode, close_when_done: bool) {
        let selected_presets = self.selected_presets();
        if selected_presets.is_empty() {
            self.log("Select at least one item.");
            if close_when_done {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }

        self.running_mode = Some(mode);
        self.close_when_done = close_when_done;
        self.progress = Some((0, selected_presets.len(), "Starting..."));
        self.preset_stats.clear();
        self.save_settings();

        let verb = match mode {
            RunMode::Analyze => "Analyzing",
            RunMode::Clean => "Cleaning",
        };
        self.log(format!("{verb} {} categories...", selected_presets.len()));

        let min_age = (self.settings.min_age_hours > 0)
            .then(|| Duration::from_secs(self.settings.min_age_hours * 3600));
        let options = CleanOptions { mode, min_age };

        let (tx, rx) = unbounded();
        let cancel = Arc::new(AtomicBool::new(false));
        self.worker_rx = Some(rx);
        self.cancel_flag = Some(Arc::clone(&cancel));

        let repaint_ctx = ctx.clone();
        thread::spawn(move || {
            run_presets(selected_presets, options, cancel, tx, move || {
                repaint_ctx.request_repaint();
            });
        });
    }

    fn poll_worker(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.worker_rx.clone() else {
            return;
        };

        let mut finished = false;
        while let Ok(message) = rx.try_recv() {
            match message {
                WorkerMessage::Log(line) => self.log(line),
                WorkerMessage::Progress {
                    index,
                    total,
                    preset_name,
                } => {
                    self.progress = Some((index, total, preset_name));
                }
                WorkerMessage::PresetStats { preset_id, stats } => {
                    self.preset_stats.insert(preset_id, stats);
                }
                WorkerMessage::Finished {
                    mode,
                    stats,
                    cancelled,
                } => {
                    let size_str = format_bytes(stats.bytes_affected);
                    let status = if cancelled { "Cancelled" } else { "Done" };
                    let summary = match mode {
                        RunMode::Analyze => format!(
                            "{status} (Scan): {size_str} across {} files ({} skipped)",
                            stats.files_affected, stats.skipped
                        ),
                        RunMode::Clean => format!(
                            "{status} (Clean): freed {size_str} ({} files, {} skipped)",
                            stats.files_affected, stats.skipped
                        ),
                    };
                    self.log(summary.clone());
                    self.last_summary = Some(summary);
                    self.running_mode = None;
                    self.progress = None;
                    self.cancel_flag = None;
                    self.worker_rx = None;
                    finished = true;
                }
            }
        }

        if finished && self.close_when_done {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for CacheCleanerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker(ctx);

        if self.auto_clean_requested && !self.auto_clean_started {
            self.auto_clean_started = true;
            self.begin_run(ctx, RunMode::Clean, true);
        }

        let busy = self.is_busy();

        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Cache Cleaner");
                ui.separator();
                if self.is_admin {
                    ui.colored_label(egui::Color32::from_rgb(80, 200, 120), "Administrator");
                } else {
                    ui.label("Standard User");
                    if ui
                        .add_enabled(!busy, egui::Button::new("Restart as Admin"))
                        .clicked()
                    {
                        self.save_settings();
                        match restart_as_admin() {
                            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                            Err(error) => self.log(format!("Elevation error: {error}")),
                        }
                    }
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!busy, egui::Button::new("Select All")).clicked() {
                    self.selected.fill(true);
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("Unselect All"))
                    .clicked()
                {
                    self.selected.fill(false);
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("Safe Defaults"))
                    .clicked()
                {
                    for (checked, preset) in self.selected.iter_mut().zip(self.presets.iter()) {
                        *checked = preset.default_enabled;
                    }
                }

                ui.separator();
                ui.label("File age:");
                let age_label = age_label(self.settings.min_age_hours);
                ui.add_enabled_ui(!busy, |ui| {
                    egui::ComboBox::from_id_salt("age_filter")
                        .selected_text(age_label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.settings.min_age_hours, 0, "All files (0h)");
                            ui.selectable_value(
                                &mut self.settings.min_age_hours,
                                24,
                                "Older than 24h",
                            );
                            ui.selectable_value(
                                &mut self.settings.min_age_hours,
                                72,
                                "Older than 3 days",
                            );
                            ui.selectable_value(
                                &mut self.settings.min_age_hours,
                                168,
                                "Older than 7 days",
                            );
                        });
                });
            });

            ui.add_space(6.0);

            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_min_height(240.0);
                ui.set_max_height(270.0);
                egui::ScrollArea::vertical()
                    .id_salt("targets_scroll")
                    .show(ui, |ui| {
                        for category in PresetCategory::ALL {
                            ui.strong(category.label());
                            for (index, preset) in self.presets.iter().enumerate() {
                                if preset.category != category {
                                    continue;
                                }
                                ui.horizontal(|ui| {
                                    ui.add_enabled_ui(!busy, |ui| {
                                        ui.checkbox(&mut self.selected[index], preset.name);
                                    });
                                    if preset.requires_admin && !self.is_admin {
                                        ui.colored_label(
                                            egui::Color32::from_rgb(220, 170, 60),
                                            "[Admin]",
                                        );
                                    }
                                    if let Some(stats) = self.preset_stats.get(preset.id) {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.weak(format!(
                                                    "{} ({} files)",
                                                    format_bytes(stats.bytes_affected),
                                                    stats.files_affected
                                                ));
                                            },
                                        );
                                    }
                                });
                            }
                            ui.add_space(4.0);
                        }
                    });
            });

            ui.add_space(6.0);

            let autostart_resp = ui.add_enabled_ui(!busy, |ui| {
                ui.checkbox(
                    &mut self.settings.auto_clean_at_startup,
                    "Auto clean at Windows startup",
                )
            });
            if autostart_resp.inner.changed() {
                match set_autostart(self.settings.auto_clean_at_startup) {
                    Ok(()) => self.save_settings(),
                    Err(error) => {
                        self.settings.auto_clean_at_startup = !self.settings.auto_clean_at_startup;
                        self.log(format!("Autostart error: {error}"));
                    }
                }
            }

            ui.add_space(6.0);

            if let Some((index, total, name)) = self.progress {
                let fraction = if total == 0 {
                    0.0
                } else {
                    index as f32 / total as f32
                };
                ui.horizontal(|ui| {
                    ui.add(
                        egui::ProgressBar::new(fraction)
                            .text(format!("{index}/{total}: {name}"))
                            .desired_width(ui.available_width() - 90.0),
                    );
                    if ui.button("Cancel").clicked() {
                        if let Some(flag) = &self.cancel_flag {
                            flag.store(true, Ordering::Relaxed);
                            self.log("Cancelling...");
                        }
                    }
                });
            } else {
                ui.columns(2, |columns| {
                    if columns[0]
                        .add_sized(
                            [columns[0].available_width(), 34.0],
                            egui::Button::new("Analyze (Dry Run)"),
                        )
                        .clicked()
                    {
                        self.begin_run(ctx, RunMode::Analyze, false);
                    }
                    if columns[1]
                        .add_sized(
                            [columns[1].available_width(), 34.0],
                            egui::Button::new("Clean Selected"),
                        )
                        .clicked()
                    {
                        self.begin_run(ctx, RunMode::Clean, false);
                    }
                });
            }

            if let Some(summary) = &self.last_summary {
                ui.add_space(4.0);
                ui.strong(summary);
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Log");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Clear Log").clicked() {
                        self.log_lines.clear();
                    }
                });
            });

            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_min_height(140.0);
                egui::ScrollArea::vertical()
                    .id_salt("log_scroll")
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.log_lines {
                            ui.monospace(line);
                        }
                    });
            });
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_settings();
    }
}

fn age_label(hours: u64) -> &'static str {
    match hours {
        0 => "All files (0h)",
        24 => "Older than 24h",
        72 => "Older than 3 days",
        168 => "Older than 7 days",
        _ => "Custom",
    }
}
