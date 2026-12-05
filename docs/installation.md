# Установка

## Установка (Windows 10/11)

### Авто — одним файлом

1. Скачай **[ETS2 Radio DJ.exe](https://github.com/bmarcnhii1-max/ets2-radio-dj/releases/latest)** со страницы [Releases](https://github.com/bmarcnhii1-max/ets2-radio-dj/releases) и запусти — все файлы уже внутри exe
2. Экран установки: галочки «автозапуск, ярлык, виджет, прописать в игру» → **Установить**
3. Радио работает **в фоне без окна**: сервер стартует через `pythonw` и поднимается сам при входе в Windows
4. В игре: **Radio → Custom → YT Automix DJ**

Повторный запуск — компактный лаунчер: статус сервера, «Открыть панель», перезапуск.
Закрытие окна уводит в трей — радио продолжает играть. Выход из трея гасит сервер.

Лаунчер: `--install` — установка/обновление файлов, `--auto` — установка без нажатия кнопки.

Ручной вариант: `install_radio.bat` (виден каждый шаг).

### Ручная установка

```
py -3 -m pip install -r requirements.txt
py -3 server.py
start_radio.bat   # сервер + SMTC-мост для медиа-кнопок
```

Затем пропиши в `Documents\Euro Truck Simulator 2\live_streams.sii` (внутри `live_streams: (N,`):

```
	.stream_data[]: "http://127.0.0.1:5000/radio.mp3|YT Automix DJ|Custom|RU|128|1",
```

и увеличь счётчик `N` на 1. Либо кнопка **«Прописать»** в настройках веб-интерфейса делает это сама.

## Установка (Linux)

```bash
git clone https://github.com/bmarcnhii1-max/ets2-radio-dj
cd ets2-radio-dj
./install_linux.sh
ets2radio
```

Или без git — одним файлом:

```bash
curl -fsSL https://github.com/bmarcnhii1-max/ets2-radio-dj/releases/latest/download/install_linux.sh | bash
ets2radio
```

Установщик кладёт проект в `~/.local/share/ets2-radio-dj`, создаёт изолированный venv
и команду `ets2radio`. Нужны `python3` (3.10+) и `ffmpeg`. Повторный запуск
`install_linux.sh` обновляет код, не трогая настройки, историю и токены.

Игра на Linux (нативная версия или Proton) видит радио по `127.0.0.1:5000` так же,
как на Windows: вкладка «Настройки» → «Прописать». Виджет Game Bar и SMTC-мост —
только Windows; на Linux интерфейс открывается в браузере, медиа-клавиши не
подключены. OBS-оверлей `/overlay` работает как обычно.

## Вход в Google Music (опционально)

Без аккаунта работает поиск, подборки и станции. Лайки/история/плейлисты — после входа:

1. Настройки → Аккаунт → **Google OAuth (без куки)**
2. Один раз создай OAuth-клиент типа **TVs and Limited Input devices** в
   [Google Cloud Console](https://console.cloud.google.com/apis/credentials) и вставь Client ID/Secret —
   сервер запомнит их навсегда
3. Кнопка → Google откроется сам → введи код → готово

> Пока приложение в статусе *Testing*, Google убивает refresh-токен раз в 7 дней —
> просто нажми кнопку входа снова, или опубликуй приложение (**Publish App**) в OAuth consent screen.