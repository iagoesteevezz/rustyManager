<!-- Written by docs/readme/make.js -->
<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.it.md">Italiano</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <b>Українська</b>
</p>

<a href="https://rustymanager.iagoestevez.com/?lang=uk"><img alt="RustyManager" src="../../docs/site/share.jpg" width="100%"></a>

<h1 align="center">Твій ПК під наглядом — лише 2,1&nbsp;МБ.</h1>

<p align="center"><b>Альтернатива Microsoft PC Manager, написана мовою Rust і розроблена так, щоб використовувати лише частину оперативної пам’яті.</b></p>

<p align="center">Вона очищає диск, звільняє пам’ять, допомагає керувати застосунками та контролює автозапуск і захист. Решту часу програма тихо працює біля годинника.</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><h3>2,1 МБ</h3>оперативної пам’яті в режимі очікування<br><sub>PC Manager: 241 МБ</sub></td>
    <td align="center" width="33%"><h3>1</h3>процес<br><sub>PC Manager: 3 процеси</sub></td>
    <td align="center" width="33%"><h3>1,9 МБ</h3>на диску<br><sub>PC Manager: 207 МБ</sub></td>
  </tr>
</table>

<p align="center"><sub>Виміряно одночасно на одному ПК з Windows 11, без відкритих вікон і з вимкненими автоматичними функціями RustyManager. PC Manager 3.23.5.</sub></p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/rustyManager/releases/latest"><img alt="Остання версія" src="https://img.shields.io/github/v/release/iagoesteevezz/rustyManager?label=%D0%9E%D1%81%D1%82%D0%B0%D0%BD%D0%BD%D1%8F%20%D0%B2%D0%B5%D1%80%D1%81%D1%96%D1%8F&labelColor=101a3d&color=f0581f"></a>
  <a href="https://github.com/iagoesteevezz/rustyManager/releases"><img alt="Завантаження" src="https://img.shields.io/github/downloads/iagoesteevezz/rustyManager/total?label=%D0%97%D0%B0%D0%B2%D0%B0%D0%BD%D1%82%D0%B0%D0%B6%D0%B5%D0%BD%D0%BD%D1%8F&labelColor=101a3d&color=2348e8"></a>
  <img alt="Windows 11 x64" src="https://img.shields.io/badge/Windows%2011-x64-2348e8?labelColor=101a3d">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-2348e8?labelColor=101a3d&logo=rust">
  <a href="../../LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-2348e8?labelColor=101a3d"></a>
</p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/rustyManager/releases/latest"><img alt="Завантажити для Windows" src="https://img.shields.io/badge/%D0%97%D0%B0%D0%B2%D0%B0%D0%BD%D1%82%D0%B0%D0%B6%D0%B8%D1%82%D0%B8%20%D0%B4%D0%BB%D1%8F%20Windows-f0581f?style=for-the-badge"></a>
  <a href="https://rustymanager.iagoestevez.com/?lang=uk"><img alt="rustymanager.iagoestevez.com" src="https://img.shields.io/badge/rustymanager.iagoestevez.com-2348e8?style=for-the-badge"></a>
  <br>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="Підтримати" src="https://img.shields.io/badge/%D0%9F%D1%96%D0%B4%D1%82%D1%80%D0%B8%D0%BC%D0%B0%D1%82%D0%B8-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="Пригостити мене кавою" src="https://img.shields.io/badge/%D0%9F%D1%80%D0%B8%D0%B3%D0%BE%D1%81%D1%82%D0%B8%D1%82%D0%B8%20%D0%BC%D0%B5%D0%BD%D0%B5%20%D0%BA%D0%B0%D0%B2%D0%BE%D1%8E-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <a href="https://rustyard.store/apps/rustymanager/"><img alt="Listed on Rustyard" src="https://rustyard.store/badge.svg"></a>
</p>

<p align="center">
  <img alt="Головна сторінка, сховище та перевірка ПК; прикладові дані, знімки екрана англійською." src="../../docs/site/home-en.webp" width="32%">
  <img alt="" src="../../docs/site/storage-en.webp" width="32%">
  <img alt="" src="../../docs/site/health-en.webp" width="32%">
</p>
<p align="center"><sub>Головна сторінка, сховище та перевірка ПК; прикладові дані, знімки екрана англійською.</sub></p>

## Можливості

- **Огляд.** Використання пам’яті та застарілі тимчасові файли — і що з ними робити.<br><sub>Перевірка ПК · Прискорення · Розумне прискорення · Час роботи в застосунках</sub>
- **Сховище.** Переглянь, що займає місце на диску, і звільни його.<br><sub>Глибоке очищення · Аналіз диска · Великі файли · Дублікати файлів · Завантажені файли</sub>
- **Застосунки.** Запущені програми, автозапуск і те, чим ти більше не користуєшся.<br><sub>Процеси · Автозапуск · Видалення застосунків · Залишкові файли</sub>
- **Захист.** Стан Windows і причини проблем із підключенням до інтернету.<br><sub>Перевірка на віруси · Windows Update · Перевірка мережі · Тест швидкості · Драйвери · Спливні вікна · Панель завдань</sub>
- **Інструменти.** Невеликі корисні інструменти завжди під рукою.<br><sub>Знімок екрана · Розпізнавання тексту на екрані · Панель на робочому столі · Інструменти для виділеного тексту · Власні посилання</sub>

Інтерфейс українською, англійською та іспанською мовами; світла й темна теми. Нові версії можна знаходити, перевіряти та встановлювати в розділі «Налаштування».

## Спочатку перевірка. Рішення — за тобою.

- **Побачиш усе до видалення.** Перевірка ПК і глибоке очищення показують, що можна видалити та скільки місця це займає. Нічого не буде видалено без твого підтвердження.
- **Файли потрапляють до Кошика.** Великі файли, дублікати та завантаження можна відновити з Кошика.
- **Застосунки автозапуску вимикаються, а не видаляються.** Використовується той самий перемикач, що й у Диспетчері завдань. Тому їх можна знову ввімкнути в будь-якому з цих місць.
- **Windows залишається недоторканою.** Програма ніколи не пропонує завершувати власні процеси Windows і запитує права адміністратора лише тоді, коли цього потребує дія.
- **Про пам’ять — без перебільшень.** Прискорення видаляє застарілі тимчасові файли та звільняє пам’ять, якою застосунки наразі не користуються. За потреби вони знову її отримають, а RustyManager пояснить це під час першого запуску функції.

## Завантажити

1. Завантаж файл `RustyManager-…-x64.exe` з останнього випуску.
2. Відкрий його. Встановлення не потрібне, права адміністратора не запитуються.
3. Щоб програма запускалася щодня, увімкни відповідний параметр у розділі «Налаштування». Там само можна встановлювати нові версії.

> [!NOTE]
> Windows може попередити про нове завантаження: **Докладніше › Усе одно запустити**. Без облікового запису, реклами та телеметрії.

> [!IMPORTANT]
> **Завантажуй RustyManager лише зі сторінки [Releases](https://github.com/iagoesteevezz/rustyManager/releases) цього репозиторію.** Поруч із кожним файлом GitHub показує його контрольну суму SHA-256.

GitHub збирає кожен випуск із цього вихідного коду. Щоб перевірити завантажений файл:

```sh
gh attestation verify RustyManager-0.2.0-x64.exe -R iagoesteevezz/rustyManager
```

**Щоб видалити програму:** вимкни запуск разом із Windows у розділі «Налаштування», клацни правою кнопкою миші її піктограму та вибери «Вийти», а потім видали файл. Після цього нічого не працюватиме у фоновому режимі. Твої налаштування зберігаються в `%LOCALAPPDATA%\RustyManager`; за потреби цю папку також можна видалити.

Щось не працює або маєш ідею? [Повідом про це](https://github.com/iagoesteevezz/rustyManager/issues/new/choose) зручною для тебе мовою.

## Зібрати програму

Потрібні Rust із набором інструментів `stable-x86_64-pc-windows-gnullvm` та [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw). У Git Bash виконай:

```sh
. ./env.sh
cargo build --release --locked
cargo test --locked
```

---

[Історія змін](../../CHANGELOG.md) · [MIT](../../LICENSE)

<sub>Ліцензія MIT. RustyManager — незалежний проєкт, не пов’язаний із Microsoft. Windows і PC Manager є торговельними марками Microsoft. На зображеннях використано прикладові дані.</sub>
