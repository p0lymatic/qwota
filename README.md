# ◈ qwota

**Сколько ещё можно поработать с агентом?** `qwota` показывает, сколько осталось до лимита подписки и когда он обновится. Одна команда для Codex, Antigravity и Claude Code.

```text
  ◈  qwota  ·  subscription headroom

  Codex
    codex / 5h                   ━━━━━━━━━━━━━┄┄┄┄┄┄┄   65.0% left  ·  reset 2h 14m
    codex / 7d                   ━━━━━━━━━━━━━━━━━━━┄   95.0% left  ·  reset 6d 08h
```

В терминале полоски меняют цвет по мере приближения к лимиту. При перенаправлении вывода остаётся обычный текст. Запросы к разным CLI идут параллельно, на каждый отводится до 8 секунд.

## Установка

Для сборки нужны Rust и Cargo. Запусти команду из корня репозитория.

```sh
cargo install --path . --locked
qwota
```

`cargo install` обычно кладёт бинарник в `~/.cargo/bin`. Если хочется увидеть квоту только одного агента, укажи его имя.

```sh
qwota codex
qwota antigravity
qwota claude
NO_COLOR=1 qwota
```

## Откуда берутся цифры

| Агент | Источник | Что нужно |
| --- | --- | --- |
| Codex | `account/rateLimits/read` через локальный `codex app-server` | `codex` в PATH и аккаунт ChatGPT с доступными квотами |
| Antigravity | `agy usage --json` | `agy` 1.5.22 или новее в PATH и вход в аккаунт Google с доступными квотами |
| Claude Code | Данные `rate_limits` из статусной строки | Подписка Claude и настройка ниже |

Codex и Antigravity отвечают на запрос квоты без модельного прогона. Если аккаунт не предоставляет цифры, `qwota` пишет об этом.

### Подключить Claude Code

Добавь `statusLine` в `~/.claude/settings.json`. Если статусная строка уже настроена, пропускай входной JSON через `qwota claude-statusline` в своём скрипте и сохраняй прежний вывод.

```json
{
  "statusLine": {
    "type": "command",
    "command": "qwota claude-statusline"
  }
}
```

При необходимости впиши абсолютный путь к бинарнику. После обновления статусной строки `qwota claude` покажет полученные окна. В локальный кеш `$XDG_CACHE_HOME/qwota/claude.json` (обычно `~/.cache/qwota/claude.json`) попадают только данные квоты и время снимка. Снимок общий для локальных сессий Claude Code. Данные старше 15 минут и проценты окон, время сброса которых уже прошло, считаются неизвестными. В самом Claude Code квоту можно посмотреть командой `/usage`.

## Когда пора остановиться

`qwota agent` печатает одну строку JSON. Его удобно вызвать из shell-инструмента агента или сценария.

```sh
qwota agent codex
qwota agent antigravity --reserve 15 --group "Gemini Models"
qwota agent claude
```

```json
{"decision":"pause","error":null,"observed_at":null,"provider":"codex","reserve_percent":10,"windows":[{"group":"codex","remaining_count":null,"remaining_percent":7.0,"resets_at":1798672184,"window":"5h"}]}
```

| Решение | Код выхода | Что делать |
| --- | ---: | --- |
| `continue` | 0 | Можно взять следующий кусок работы |
| `pause` | 10 | Дойти до безопасной точки и сохранить прогресс |
| `stop` | 11 | Квота исчерпана или провайдер сообщил блокировку |
| `unknown` | 12 | Данных для решения не хватает |

По умолчанию `pause` срабатывает на 10% остатка или меньше. У лимитов, заданных только числом единиц, решение `stop` срабатывает при нуле. Без `--group` учитываются все возвращённые окна выбранного провайдера. `--group` принимает имя из вывода `qwota`. Временные отметки приходят в секундах Unix.

### Навык для агентов

В репозитории лежит готовый навык [qwota](skills/qwota/SKILL.md). Скопируй его в каталог своего агента.

```sh
# Codex
install -Dm644 skills/qwota/SKILL.md ~/.agents/skills/qwota/SKILL.md
# Antigravity
install -Dm644 skills/qwota/SKILL.md ~/.gemini/config/skills/qwota/SKILL.md
# Claude Code
install -Dm644 skills/qwota/SKILL.md ~/.claude/skills/qwota/SKILL.md
```

Для длинной задачи можно дать агенту такой запрос. **«Используй qwota и оставь 15% квоты. Если приблизишься к порогу, сохрани прогресс и остановись».**

Интерфейсы провайдеров описаны в документации. [Codex App Server](https://learn.chatgpt.com/docs/app-server) · [Antigravity CLI usage](https://antigravity.google/docs/cli/commands/usage/) · [Статусная строка Claude Code](https://code.claude.com/docs/en/statusline)
