<p align="center">
  <img src="docs/images/header.svg" width="100%" alt="Resolution Switch — переключение разрешения и частоты монитора в Windows x64">
</p>

<p align="center">
  <a href="https://github.com/TheaterRT/Resolution-Switch/releases/latest"><img alt="Последняя версия" src="https://img.shields.io/github/v/release/TheaterRT/Resolution-Switch?style=flat-square&amp;label=release&amp;labelColor=173332&amp;color=70dfac"></a>
  <a href="https://github.com/TheaterRT/Resolution-Switch/releases"><img alt="Загрузки релизов" src="https://img.shields.io/github/downloads/TheaterRT/Resolution-Switch/total?style=flat-square&amp;label=downloads&amp;labelColor=173332&amp;color=9bdad3"></a>
  <a href="LICENSE"><img alt="Лицензия MIT" src="https://img.shields.io/github/license/TheaterRT/Resolution-Switch?style=flat-square&amp;label=license&amp;labelColor=173332&amp;color=ffd187"></a>
</p>

<p align="center">
  <strong><a href="https://github.com/TheaterRT/Resolution-Switch/releases/download/v0.7.2/ResolutionSwitch-0.7.2.zip">Скачать для Windows x64 · ZIP</a></strong>
  &nbsp; · &nbsp; <a href="docs/images/main.png">Главное окно</a>
  &nbsp; · &nbsp; <a href="docs/USAGE.md">Управление</a>
  &nbsp; · &nbsp; <a href="docs/BUILD.md">Сборка</a>
  &nbsp; · &nbsp; <a href="https://github.com/TheaterRT/Resolution-Switch/issues/new/choose">Сообщить об ошибке</a>
</p>

**Resolution Switch** меняет разрешение и частоту выбранного монитора. Нажмите строку с нужным разрешением, а для возврата нажмите <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>R</kbd>. Повторное нажатие переключает между двумя последними режимами.

<p align="center">
  <img src="docs/images/rates.png" width="864" alt="На первом из трёх мониторов открыта таблица частот для 1920 × 1080. Текущий режим — 2560 × 1440 при 240 Гц.">
</p>

## Первый запуск

1. Скачайте [ResolutionSwitch-0.7.2.zip](https://github.com/TheaterRT/Resolution-Switch/releases/download/v0.7.2/ResolutionSwitch-0.7.2.zip), распакуйте архив и запустите `resolution-switch.exe`. Установка и права администратора не нужны.
2. Выберите монитор на верхней панели. Колесо мыши листает страницы внутри выбранного монитора.
3. Проверьте число **Гц** справа. Клик по разрешению сразу включает показанную частоту. Чтобы выбрать другую, нажмите на само число Гц.

> [!IMPORTANT]
> Подтверждения и таймера возврата нет. Перед переключением убедитесь, что монитор поддерживает режим и Windows разрешила использовать сочетание клавиш. Закрытие программы оставляет выбранный режим активным.

## Что удобно держать под рукой

| Действие | Как это сделать |
| --- | --- |
| Сохранить часто используемое разрешение | Нажмите ☆ у строки. У каждого монитора своё избранное. |
| Вернуться из другого окна | Нажмите <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>R</kbd>. Сочетание можно заменить через ⚙. |
| Добавить свой режим | Откройте **+ Разрешение**. После проверки режим появится в списке. Экран переключится при выборе строки. |
| Обновить список после подключения монитора | Нажмите ↻ или <kbd>F5</kbd>. |

<details>
<summary><strong>Свой режим и смена сочетания клавиш</strong></summary>

<p>В форме «Своё разрешение» вводятся ширина, высота и частота в целых герцах. Драйвер может отклонить сочетание этих значений.</p>

<img src="docs/images/custom.png" width="864" alt="Добавление разрешения 1080 × 1080 при 240 Гц">

<p>Настройки возврата открываются шестерёнкой справа вверху. Если новое сочетание занято, прежнее остаётся зарегистрированным.</p>

<img src="docs/images/settings.png" width="864" alt="Выбор сочетания клавиш в настройках возврата">

</details>

Избранное, ручные режимы, сочетание клавиш и одна пара режимов для возврата хранятся в памяти до закрытия. Пара общая для всех мониторов. Если после первого экрана вы переключили второй, кнопка ↶ вернёт режим второго.

## Как это работает

Приложение написано на Rust и использует Win32 через [windows-sys](https://github.com/microsoft/windows-rs). Перед переключением оно проверяет исходный и выбранный режимы через `CDS_TEST`, затем сверяет результат с Windows. Проверка драйвера не гарантирует, что монитор покажет изображение.

Для горячей клавиши используется `RegisterHotKey`. У программы нет собственного драйвера, службы или отдельного фонового процесса. Она не запрашивает сохранение режима в реестре.

[Инструкция и частые вопросы](docs/USAGE.md) · [Сборка и проверки](docs/BUILD.md) · [Участие](CONTRIBUTING.md) · [Безопасность](SECURITY.md) · [Лицензия MIT](LICENSE)
