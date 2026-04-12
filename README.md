# CacheCleaner
Cache cleaner on Rust language from ChatGPT 5.4
Project Description
CacheCleaner - Windows utility designed to clean temporary files, browser caches, crash dumps, shader caches, and other safe system caches.
Simply download the pre-compiled CacheCleaner.exe from Releases and run it.
Note: Running as Administrator is recommended for a more thorough cleanup.
3. Features

    Windows Temp folders
    %TEMP%
    %LOCALAPPDATA%\Temp
    Browser Cache: Edge / Chrome / Firefox
    Crash dumps
    DirectX / NVIDIA shader cache
    Windows Error Reports
    Windows Update cache
    Old cache files: *.old, *.bak, *.tmp, *.etl

4. Safety & Security

    The program automatically skips files that are currently in use or locked.
    No additional runtimes required.
    Settings are stored in %LOCALAPPDATA%\CacheCleaner\settings.json.

5. Build Instructions (for Developers)
To build the project from source, use the following command:
cargo build --release


CacheCleaner Это Windows-утилита для очистки временных файлов, кэшей браузеров, crash dumps, shader cache и других безопасных системных кэшей.

Что нужно пользователю
Пользователю не нужно устанавливать Rust или .NET.
Достаточно скачать готовый CacheCleaner.exe из Releases и запустить его.
Для более глубокой очистки желательно запускать от имени администратора.

Что умеет очищать

Windows Temp
%TEMP%
%LOCALAPPDATA%\Temp
Edge / Chrome / Firefox cache
Crash dumps
DirectX / NVIDIA shader cache
Windows Error Reports
Windows Update cache
old cache files: *.old, *.bak, *.tmp, *.etl
Безопасность

Программа пропускает занятые или заблокированные файлы
Не требует установки дополнительных runtime
Настройки сохраняются в %LOCALAPPDATA%\CacheCleaner\settings.json
Сборка для разработчиков:
cargo build --release

