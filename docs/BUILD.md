# Сборка для Windows x64

## Обычная сборка

Понадобятся стабильный Rust с целевой платформой `x86_64-pc-windows-msvc`, средства сборки Visual Studio с компонентами C++ и Windows SDK. Минимальная версия компилятора в Cargo.toml — 1.88. Запускайте команды из корня проекта. В нём лежат настройки линкера и готовый ресурс иконки.

```powershell
git clone https://github.com/TheaterRT/Resolution-Switch.git
cd Resolution-Switch
rustup toolchain install stable-x86_64-pc-windows-msvc --component rustfmt,clippy
cargo +stable-x86_64-pc-windows-msvc fetch --locked
cargo +stable-x86_64-pc-windows-msvc build --release --locked --offline
```

Исполняемый файл появится в `target/release/resolution-switch.exe`. Он содержит иконку и зимнюю иллюстрацию. Внешние файлы оформления ему не нужны.

```powershell
cargo +stable-x86_64-pc-windows-msvc fmt --check
cargo +stable-x86_64-pc-windows-msvc clippy --offline --locked --all-targets -- -D warnings
cargo +stable-x86_64-pc-windows-msvc test --release --offline --locked --all-targets
```

Тесты используют модели дисплеев и имитируют ответы системы. В них нет реального переключения монитора.

## Что где лежит

| Файл | Содержимое |
| --- | --- |
| [src/lib.rs](../src/lib.rs) | Каталог режимов, проверка перехода, возврат и тесты логики |
| [src/main.rs](../src/main.rs) | Окно Win32, отрисовка GDI, клавиши и вызовы Windows |
| [assets](../assets) | PNG, многоразмерная иконка и готовый ресурс Windows |
| [scripts/check.py](../scripts/check.py) | Проверка исходников, зависимостей, импортов PE и содержимого ZIP |
| [scripts/reviewed.json](../scripts/reviewed.json) | Контрольные суммы проверенных файлов |

## Проверка и упаковка релиза

Для упаковки дополнительно нужны PowerShell и Python 3.11 или новее с командой `python`. Если в системе несколько окружений Rust, выберите MSVC для текущего окна PowerShell.

```powershell
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-msvc"
cargo fetch --locked
python -I scripts/check.py --source
./scripts/package.ps1
python -I scripts/check.py
```

Скрипт упаковки собирает отдельный экземпляр в `target/v0.7.2/release` и проверяет его перед созданием `dist/ResolutionSwitch-0.7.2.zip`. В архив входят EXE, краткая инструкция и три файла лицензий. Пересборка PNG и ICO требуется только при изменении логотипа. Для неё есть [scripts/icon.ps1](../scripts/icon.ps1) и понадобится GNU windres.

Проверка релиза строже обычной сборки. Она сравнивает архивы crates.io с Cargo.lock, исходники в кэше с содержимым архивов, а импорты EXE со списком [scripts/imports.txt](../scripts/imports.txt). Другие версии Rust или линкера могут изменить импорты. Если проверка остановилась, выясните причину различий перед обновлением списков и контрольных сумм.

Для опубликованной сборки 0.7.2 использовались Rust 1.99.1, rust-lld и библиотеки MSVC для x64. Если в проекте есть локальный комплект `.tools`, скрипт [cargo.ps1](../scripts/cargo.ps1) использует его. В обычной копии проекта берётся Cargo из PATH и кэш из CARGO_HOME или домашней папки пользователя. Компилятор, SDK и кэши в репозиторий не входят.

## Оформление

Для [обложки репозитория](images/social.png) и скриншотов интерфейс отрисован на тестовых данных без переключения дисплея. [Шапка README](images/header.svg) использует волны [Capsule Render](https://github.com/kyechan99/capsule-render) и анимацию [Readme Typing SVG](https://github.com/DenverCoder1/readme-typing-svg). Оба элемента встроены в SVG. Динамические значки загружает [Shields.io](https://shields.io/). При подготовке структуры пригодились [Best README Template](https://github.com/othneildrew/Best-README-Template), [BLANK_README.md](https://github.com/othneildrew/Best-README-Template/blob/main/BLANK_README.md) и [Awesome README](https://github.com/matiassingers/awesome-readme).

[Вернуться в репозиторий](../README.md)
