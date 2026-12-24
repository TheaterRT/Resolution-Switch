<p align="center">
  <img src="docs/images/header.svg" width="100%" alt="Resolution Switch — переключение разрешения и частоты монитора в Windows x64">
</p>

<p align="center">
  <a href="https://github.com/TheaterRT/Resolution-Switch/releases/latest"><img alt="Последняя версия" src="https://img.shields.io/github/v/release/TheaterRT/Resolution-Switch?style=flat-square&amp;label=release&amp;labelColor=173332&amp;color=70dfac"></a>
  <a href="https://github.com/TheaterRT/Resolution-Switch/releases"><img alt="Загрузки релизов" src="https://img.shields.io/github/downloads/TheaterRT/Resolution-Switch/total?style=flat-square&amp;label=downloads&amp;labelColor=173332&amp;color=9bdad3"></a>
  <a href="LICENSE"><img alt="Лицензия MIT" src="https://img.shields.io/github/license/TheaterRT/Resolution-Switch?style=flat-square&amp;label=license&amp;labelColor=173332&amp;color=ffd187"></a>
</p>

<p align="center">
  <strong><a href="https://github.com/TheaterRT/Resolution-Switch/releases/download/v0.7.2/ResolutionSwitch-0.7.2.zip">Скачать ZIP для Windows x64</a></strong>
  &nbsp; · &nbsp; <a href="docs/USAGE.md">Инструкция</a>
  &nbsp; · &nbsp; <a href="docs/BUILD.md">Сборка</a>
  &nbsp; · &nbsp; <a href="https://github.com/TheaterRT/Resolution-Switch/issues/new/choose">Сообщить об ошибке</a>
</p>

**Resolution Switch** меняет разрешение и частоту выбранного монитора. Например, можно перейти с 2560 × 1440 на 1920 × 1080 одним кликом, а затем вернуться в исходный режим по <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>R</kbd> прямо из другого окна.

<p align="center">
  <img src="docs/images/rates.png" width="864" alt="На первом из трёх мониторов открыта таблица частот для 1920 × 1080. Текущий режим — 2560 × 1440 при 240 Гц.">
</p>

## Первый запуск

1. Распакуйте [архив](https://github.com/TheaterRT/Resolution-Switch/releases/download/v0.7.2/ResolutionSwitch-0.7.2.zip) и запустите `resolution-switch.exe`. Установка и права администратора не нужны.
2. Выберите монитор на верхней панели. Колесо мыши листает список разрешений только для этого монитора.
3. Посмотрите на частоту справа. Если она подходит, нажмите на разрешение. Чтобы выбрать другую, нажмите на значение в герцах.

> [!IMPORTANT]
> Подтверждения и таймера возврата нет. Перед переключением убедитесь, что монитор поддерживает режим и Windows разрешила использовать сочетание клавиш. Закрытие программы оставляет выбранный режим активным.

## Управление

| Действие | Как это сделать |
| --- | --- |
| Избранное | Нажмите ☆ слева от разрешения. У каждого монитора свой список. |
| Возврат | Нажмите ↶ или <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>R</kbd>. Повторное нажатие меняет два последних режима местами. |
| Горячая клавиша | Откройте ⚙, нажмите новое сочетание и выберите «Сохранить». |
| Свой режим | Нажмите **+ Разрешение** и введите ширину, высоту и частоту. После проверки режим появится в списке. Для применения нажмите на его строку. |
| Обновление | Нажмите ↻ или <kbd>F5</kbd> после подключения монитора. |

<details>
<summary><strong>Скриншоты интерфейса</strong></summary>

<p>В <a href="docs/images/main.png">главном окне</a> зелёным отмечен текущий режим. На скриншотах показаны тестовые данные трёх мониторов.</p>

<p>В форме «Своё разрешение» вводятся ширина, высота и частота в целых герцах. Драйвер может отклонить сочетание этих значений.</p>

<img src="docs/images/custom.png" width="864" alt="Добавление разрешения 1080 × 1080 при 240 Гц">

<p>Настройки возврата открываются шестерёнкой справа вверху. Если новое сочетание занято, прежнее остаётся зарегистрированным.</p>

<img src="docs/images/settings.png" width="864" alt="Выбор сочетания клавиш в настройках возврата">

</details>

Возврат действует на монитор, который вы переключили последним. При закрытии программы история, избранное, добавленные режимы и настройки клавиш сбрасываются.

## Как это работает

Приложение написано на Rust и использует Win32 через [windows-sys](https://github.com/microsoft/windows-rs). Перед переключением оно проверяет исходный и выбранный режимы через `CDS_TEST`, затем сверяет результат с Windows. Проверка драйвера не гарантирует, что монитор покажет изображение.

Для горячей клавиши используется `RegisterHotKey`. У программы нет собственного драйвера, службы или отдельного фонового процесса. Она не запрашивает сохранение режима в реестре.

[Частые вопросы](docs/USAGE.md#частые-вопросы) · [Сборка](docs/BUILD.md) · [Как помочь](CONTRIBUTING.md) · [Безопасность](SECURITY.md) · [MIT](LICENSE)
