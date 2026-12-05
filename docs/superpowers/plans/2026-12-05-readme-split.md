# README Split Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox syntax for tracking.

**Goal:** Сократить README.md до витрины и разнести подробности по четырём файлам в docs/.

**Architecture:** README остаётся точкой входа со ссылками; docs/installation.md, docs/features.md, docs/recommendations.md и docs/notes.md хранят детали. Код и установщики не меняются.

**Tech Stack:** Markdown.

**Spec:** docs/superpowers/specs/2026-12-05-readme-split-design.md

## Global Constraints
- Язык — русский.
- README.md — 40–50 строк, со ссылками на docs/*.
- Информация из исходного README не теряется.
- Не трогать DESIGN.md, PRODUCT.md, код, тесты и установщики.

## Review Focus
- Ссылка из README на несуществующий файл → проверка: перебор ссылок.
- Потерянный раздел или команда → проверка: сличение разделов.
- Сломанная вёрстка таблицы или кода → проверка: просмотр файлов.
- Слишком длинный README → проверка: число строк.

---

### Task 1: Разнести документы

**Files:**
- Modify: README.md
- Create: docs/installation.md, docs/features.md, docs/recommendations.md, docs/notes.md

- [ ] **Step 1: Создать docs/installation.md**
  Перенести разделы «Установка (Windows 10/11)» (авто, вручную, лаунчер, прописывание в игру), «Установка (Linux)» и «Вход в Google Music» без изменений текста.

- [ ] **Step 2: Создать docs/features.md**
  Перенести «Возможности», «Веб-интерфейс» (таблица, горячие клавиши) и параметры OBS из «Заметок».

- [ ] **Step 3: Создать docs/recommendations.md**
  Перенести «Вкусовой профиль (рекомендации)» целиком, включая Last.fm и чёрный список.

- [ ] **Step 4: Создать docs/notes.md**
  Перенести «Проект на диске», оставшиеся «Заметки», «Отказ от ответственности» и «Лицензию».

- [ ] **Step 5: Переписать README.md**
  Оставить заголовок, описание, badges, схему «Как это работает», 5–6 пунктов возможностей, быстрые ссылки на установку и документы, лицензию. Цель — 40–50 строк.

- [ ] **Step 6: Проверить**
  Команды: `git diff --check`; перебор ссылок docs/*.md из README; подсчёт строк README. Ожидаемо: 0 ошибок, все ссылки существуют, README 40–50 строк.

- [ ] **Step 7: Коммит**
  `git add README.md docs/` и `git commit -m "docs: split README into topic pages"`