# ETS2 Radio DJ

Личное радио для Euro Truck Simulator 2 / ATS: играет твою музыку из YouTube Music
через встроенное «радио» игры, показывает обложку в OBS и управляется из Game Bar.

![tech](https://img.shields.io/badge/Python-3.10%2B-blue) ![tech](https://img.shields.io/badge/Windows-10%2F11-blue) ![tech](https://img.shields.io/badge/Linux-yes-blue)

## Как это работает

```
YouTube Music ──> сервер (Flask + yt-dlp) ──> ffmpeg ──> /radio.mp3 ──> ETS2 «Custom Radio»
                                              └──> веб-интерфейс / виджет Game Bar / SMTC / Discord / OBS-оверлей
```

Сервер собирает очередь из твоих лайков/истории/подборок, подмешивает рекомендации,
перекодирует поток в MP3 и отдаёт игре как обычную интернет-радиостанцию.

## Возможности

- 6 режимов подборок: Мой Вайб, Микс, Волна трека, Новинки, Лайки, История
- Очередь, рекомендации по твоему вкусу, текст песен, 30 интернет-станций
- Виджет Game Bar, OBS-оверлей, Discord Rich Presence, медиа-клавиши
- Google OAuth без куки, вход один раз

## Установка

- **Windows:** установщик одним файлом со страницы [Releases](https://github.com/bmarcnhii1-max/ets2-radio-dj/releases/latest) → [подробная инструкция](docs/installation.md)
- **Linux:** `curl -fsSL https://github.com/bmarcnhii1-max/ets2-radio-dj/releases/latest/download/install_linux.sh | bash` → [подробная инструкция](docs/installation.md)

## Подробнее

- [Установка, OAuth и привязка к игре](docs/installation.md)
- [Возможности, веб-интерфейс и OBS](docs/features.md)
- [Вкусовой профиль и рекомендации](docs/recommendations.md)
- [Заметки, структура проекта и лицензия](docs/notes.md)

Лицензия: ApacheNC License, Version 1.0 (Apache-2.0 + No Anthropic). Проект для личного использования; подробности — в [заметках](docs/notes.md).