# CacheCleaner

Fast, safe Windows cache & trace cleaner written in Rust (`eframe` / `egui`).

## Features

- **Analyze (Dry Run)** before deleting — see exact file counts and sizes (MB/GB) per category.
- **System caches:** User/Windows Temp (deduplicated), Crash Dumps (`Local`, `Minidump`, `MEMORY.DMP`), Windows Error Reports (WER), Windows Update (`SoftwareDistribution\Download`), Delivery Optimization, Explorer Thumbnails, Old Temp/Log files (`*.old`, `*.bak`, `*.tmp`, `*.etl`).
- **Browser caches:** Microsoft Edge, Google Chrome, Mozilla Firefox (with profile discovery).
- **GPU & Shader caches:** DirectX (`D3DSCache`, `DXCache`), NVIDIA (`DXCache`, `GLCache`, `NV_Cache`), AMD (`DxCache`, `GLCache`, `VkCache`), Intel (`ShaderCache`).
- **Apps & Developer caches (opt-in):** Discord, VS Code, `npm`, `pip`, `uv`, Cargo registry cache.
- **Privacy & Execution Traces (opt-in):** Windows Prefetch (`*.pf`), Recent Files & Jump Lists.

## Safety & UX

- **Symlink / Junction protection:** skips symlinks and Windows reparse points instead of traversing into targets.
- **File age filter:** optionally skip recently modified files (`All files`, `> 24h`, `> 3 days`, `> 7 days`).
- **Locked files:** automatically skips files currently in use.
- **UAC elevation:** shows Admin status and includes a **Restart as Admin** button.
- **Cancellable & responsive:** live progress bar, **Cancel** button, bounded log, and `--autoclean` startup option.
- Settings are stored in `%LOCALAPPDATA%\CacheCleaner\settings.json`.

## Build Instructions

```powershell
cd rust-cache-cleaner
cargo build --release
```

Run tests:

```powershell
cd rust-cache-cleaner
cargo test
```

---

## Описание (RU)

**CacheCleaner** — быстрая и безопасная утилита для Windows на языке Rust для анализа и очистки системных кэшей, кэшей браузеров, шейдеров GPU и следов запуска программ.

### Возможности

- **Режим анализа (Dry Run):** подсчёт количества файлов и занимаемого места (МБ/ГБ) по каждой категории перед удалением.
- **Система:** Temp (без дублирования `%TEMP%` и `LocalAppData\Temp`), Crash Dumps, Windows Error Reports (WER), кэш Windows Update, Delivery Optimization, кэш миниатюр Проводника, старые временные файлы (`*.old`, `*.bak`, `*.tmp`, `*.etl`).
- **Браузеры:** Microsoft Edge, Google Chrome, Mozilla Firefox.
- **GPU и шейдеры:** DirectX, NVIDIA, AMD, Intel.
- **Приложения и разработка (опционально):** Discord, VS Code, кэши `npm`, `pip`, `uv`, Cargo.
- **Приватность и следы запуска (опционально):** Windows Prefetch (`*.pf`), Recent Files и Jump Lists.

### Безопасность и удобство

- Игнорирует симлинки и junction-точки (reparse points).
- Фильтр по возрасту файлов (`0ч`, `> 24ч`, `> 3 дней`, `> 7 дней`).
- Автоматически пропускает занятые системой файлы.
- Кнопка перезапуска от имени администратора (**Restart as Admin**) и прогресс-бар с отменой (**Cancel**).
- Настройки сохраняются в `%LOCALAPPDATA%\CacheCleaner\settings.json`.

### Сборка из исходников

```powershell
cd rust-cache-cleaner
cargo build --release
```
