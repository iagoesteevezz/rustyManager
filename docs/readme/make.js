// node docs/readme/make.js: writes the README in every language, with the texts of the web page (docs/site) and those here.
const fs = require("fs"), root = `${__dirname}/../../`;
const read = name => fs.readFileSync(root + name, "utf8").replace(/\r/g, "");
const html = read("docs/index.html"), en = {};
for (const [, key, text] of html.matchAll(/data-t="(\w+)"[^>]*>(.*?)<\/(?:a|p|h1|h2|li|dt|dd|small)>/g)) en[key] = text;
const [TEXT, GROUPS] = [new Function(read("docs/site/lang.js") + "; return TEXT")(), new Function(read("docs/site/main.js").match(/const GROUPS = \[[^]*?\n\];/)[0] + "; return GROUPS")()];
en.groups = GROUPS.map(g => [g[0], g[1], g[3]]);

const MORE = {
  en: { remove: "**To remove it:** switch off starting with Windows in Settings, right-click its icon and choose Exit, and delete the file. Nothing of it keeps running. What you chose is in `%LOCALAPPDATA%\\RustyManager`, and you can delete that too.", name: "English", line: "An alternative to Microsoft PC Manager, written in Rust to use a fraction of the memory.", only: "**Download RustyManager only from this repository's [Releases](https://github.com/iagoesteevezz/rustyManager/releases).** GitHub shows the SHA-256 of each file next to it.", downloads: "Downloads", memory: "of memory while it waits", process: "process", processes: "processes", disk: "on disk", get: "Download", does: "What it does", look: "In nine languages, light and dark. New versions are found, checked and installed from Settings.", check: "GitHub builds every release from this code. To check yours:", help: "Something does not work, or you have an idea? [Tell us](https://github.com/iagoesteevezz/rustyManager/issues/new/choose) in the language you prefer.", build: "Build it", with: "Rust with the `stable-x86_64-pc-windows-gnullvm` toolchain and [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw). In Git Bash:", changes: "Changes", version: "Latest version", shots: "Home, Storage and Health check, with sample data" },
  es: { remove: "**Para quitarlo:** desactiva el arranque con Windows en Configuración, haz clic derecho en su icono, elige Salir y borra el archivo. No queda nada en marcha. Lo que elegiste está en `%LOCALAPPDATA%\\RustyManager`, y también puedes borrarlo.", name: "Español", line: "Una alternativa a Microsoft PC Manager, escrita en Rust para gastar una mínima parte de la memoria.", only: "**Descarga RustyManager solo desde las [versiones](https://github.com/iagoesteevezz/rustyManager/releases) de este repositorio.** GitHub muestra el SHA-256 de cada archivo a su lado.", downloads: "Descargas", memory: "de memoria mientras espera", process: "proceso", processes: "procesos", disk: "en disco", get: "Descargar", does: "Qué hace", look: "En nueve idiomas, claro y oscuro. Las versiones nuevas se buscan, se comprueban y se instalan desde Configuración.", check: "GitHub compila cada versión a partir de este código. Para comprobar la tuya:", help: "¿Algo no funciona o tienes una idea? [Cuéntanoslo](https://github.com/iagoesteevezz/rustyManager/issues/new/choose) en el idioma que prefieras.", build: "Compilarlo", with: "Rust con `stable-x86_64-pc-windows-gnullvm` y [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw). En Git Bash:", changes: "Cambios", version: "Última versión", shots: "Inicio, Almacenamiento y Revisión del PC, con datos de ejemplo" },
  fr: { remove: "**Pour le supprimer :** désactivez le démarrage avec Windows dans les paramètres, faites un clic droit sur son icône, choisissez de quitter, puis supprimez le fichier. Rien ne continue de tourner. Vos choix sont dans `%LOCALAPPDATA%\\RustyManager`, que vous pouvez aussi supprimer.", name: "Français", line: "Une alternative à Microsoft PC Manager, écrite en Rust pour n’utiliser qu’une fraction de la mémoire.", only: "**Téléchargez RustyManager uniquement depuis les [versions](https://github.com/iagoesteevezz/rustyManager/releases) de ce dépôt.** GitHub affiche le SHA-256 à côté de chaque fichier.", downloads: "Téléchargements", memory: "de mémoire en attente", process: "processus", processes: "processus", disk: "sur le disque", get: "Télécharger", does: "Ce qu’il fait", look: "En neuf langues, clair et sombre. Les nouvelles versions se cherchent, se vérifient et s’installent depuis les paramètres.", check: "GitHub compile chaque version à partir de ce code. Pour vérifier la vôtre :", help: "Un problème, une idée ? [Dites-le-nous](https://github.com/iagoesteevezz/rustyManager/issues/new/choose) dans la langue de votre choix.", build: "Le compiler", with: "Rust avec `stable-x86_64-pc-windows-gnullvm` et [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw). Dans Git Bash :", changes: "Changements", version: "Dernière version", shots: "Accueil, Stockage et Bilan du PC, avec des données d’exemple" },
  de: { remove: "**Entfernen:** Schalte in den Einstellungen den Start mit Windows aus, klicke mit der rechten Maustaste auf das Symbol, beende es und lösche die Datei. Nichts läuft weiter. Deine Auswahl liegt in `%LOCALAPPDATA%\\RustyManager`; auch das kannst du löschen.", name: "Deutsch", line: "Eine Alternative zu Microsoft PC Manager, geschrieben in Rust, mit einem Bruchteil des Arbeitsspeichers.", only: "**Lade RustyManager nur aus den [Releases](https://github.com/iagoesteevezz/rustyManager/releases) dieses Repositorys.** GitHub zeigt neben jeder Datei ihren SHA-256.", downloads: "Downloads", memory: "Arbeitsspeicher im Wartezustand", process: "Prozess", processes: "Prozesse", disk: "auf der Festplatte", get: "Herunterladen", does: "Was es kann", look: "In neun Sprachen, hell und dunkel. Neue Versionen werden in den Einstellungen gesucht, geprüft und installiert.", check: "GitHub baut jede Version aus diesem Code. So prüfst du deine:", help: "Etwas geht nicht, oder du hast eine Idee? [Sag es uns](https://github.com/iagoesteevezz/rustyManager/issues/new/choose) in deiner Sprache.", build: "Selbst bauen", with: "Rust mit `stable-x86_64-pc-windows-gnullvm` und [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw). In Git Bash:", changes: "Änderungen", version: "Neueste Version", shots: "Start, Festplatte und PC-Prüfung mit Beispieldaten" },
  it: { remove: "**Per rimuoverlo:** disattiva l’avvio con Windows nelle impostazioni, fai clic destro sulla sua icona, esci ed elimina il file. Non resta nulla in esecuzione. Le tue scelte sono in `%LOCALAPPDATA%\\RustyManager`, e puoi eliminare anche quella cartella.", name: "Italiano", line: "Un’alternativa a Microsoft PC Manager, scritta in Rust per usare una minima parte della memoria.", only: "**Scarica RustyManager solo dalle [versioni](https://github.com/iagoesteevezz/rustyManager/releases) di questo repository.** GitHub mostra lo SHA-256 accanto a ogni file.", downloads: "Download", memory: "di memoria mentre aspetta", process: "processo", processes: "processi", disk: "sul disco", get: "Scarica", does: "Cosa fa", look: "In nove lingue, chiaro e scuro. Le nuove versioni si cercano, si verificano e si installano dalle impostazioni.", check: "GitHub compila ogni versione da questo codice. Per verificare la tua:", help: "Qualcosa non va o hai un’idea? [Raccontacelo](https://github.com/iagoesteevezz/rustyManager/issues/new/choose) nella lingua che preferisci.", build: "Compilarlo", with: "Rust con `stable-x86_64-pc-windows-gnullvm` e [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw). In Git Bash:", changes: "Modifiche", version: "Ultima versione", shots: "Home, Archiviazione e Controllo del PC, con dati di esempio" },
  "pt-BR": { remove: "**Para remover:** desative o início com o Windows nas configurações, clique com o botão direito no ícone, escolha sair e exclua o arquivo. Nada continua em execução. O que você escolheu fica em `%LOCALAPPDATA%\\RustyManager`, que também pode ser excluído.", name: "Português (Brasil)", line: "Uma alternativa ao Microsoft PC Manager, escrita em Rust para usar uma fração da memória.", only: "**Baixe o RustyManager somente pelas [versões](https://github.com/iagoesteevezz/rustyManager/releases) deste repositório.** O GitHub mostra o SHA-256 ao lado de cada arquivo.", downloads: "Downloads", memory: "de memória enquanto espera", process: "processo", processes: "processos", disk: "no disco", get: "Baixar", does: "O que faz", look: "Em nove idiomas, claro e escuro. As novas versões são buscadas, verificadas e instaladas nas configurações.", check: "O GitHub compila cada versão a partir deste código. Para verificar a sua:", help: "Algo não funciona ou você tem uma ideia? [Conte para nós](https://github.com/iagoesteevezz/rustyManager/issues/new/choose) no idioma que preferir.", build: "Compilar", with: "Rust com `stable-x86_64-pc-windows-gnullvm` e [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw). No Git Bash:", changes: "Mudanças", version: "Versão mais recente", shots: "Início, Armazenamento e Verificação do PC, com dados de exemplo" },
  ja: { remove: "**削除するには:** 設定で Windows と同時に起動するのをオフにし、アイコンを右クリックして終了してから、ファイルを削除します。動き続けるものはありません。設定は `%LOCALAPPDATA%\\RustyManager` にあり、これも削除できます。", name: "日本語", line: "Microsoft PC Manager の代わりに。Rust で書かれ、メモリ使用量はごくわずか。", only: "**RustyManager は、必ずこのリポジトリの[リリース](https://github.com/iagoesteevezz/rustyManager/releases)からダウンロードしてください。** GitHub では各ファイルの横に SHA-256 が表示されます。", downloads: "ダウンロード数", memory: "待機中のメモリ", process: "プロセス", processes: "プロセス", disk: "ディスク上のサイズ", get: "ダウンロード", does: "できること", look: "9 言語、ライトとダークに対応。新しいバージョンの確認、検証、インストールは設定から行えます。", check: "すべてのリリースは、このコードから GitHub がビルドします。お手元のファイルを確かめるには：", help: "うまく動かない、アイデアがある、というときは、お好きな言語で[お知らせください](https://github.com/iagoesteevezz/rustyManager/issues/new/choose)。", build: "ビルドする", with: "`stable-x86_64-pc-windows-gnullvm` の Rust と [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw) が必要です。Git Bash で：", changes: "変更点", version: "最新バージョン", shots: "ホーム、ストレージ、PC チェック（サンプル データ）" },
  "zh-CN": { remove: "**如何移除：** 在设置中关闭随 Windows 启动，右键单击图标并退出，然后删除该文件。不会有任何东西继续运行。你的设置保存在 `%LOCALAPPDATA%\\RustyManager`，也可以一并删除。", name: "简体中文", line: "用 Rust 编写的 Microsoft PC Manager 替代品，只占用极少的内存。", only: "**请只从本仓库的[发布页](https://github.com/iagoesteevezz/rustyManager/releases)下载 RustyManager。** GitHub 会在每个文件旁显示其 SHA-256。", downloads: "下载次数", memory: "待命时的内存", process: "个进程", processes: "个进程", disk: "磁盘占用", get: "下载", does: "功能", look: "支持九种语言，浅色和深色。可以在设置中查找、校验并安装新版本。", check: "每个版本都由 GitHub 从这份代码构建。要验证你的文件：", help: "有问题或有想法？请用你喜欢的语言[告诉我们](https://github.com/iagoesteevezz/rustyManager/issues/new/choose)。", build: "自行构建", with: "需要 `stable-x86_64-pc-windows-gnullvm` 工具链的 Rust 和 [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw)。在 Git Bash 中：", changes: "更新日志", version: "最新版本", shots: "主页、存储和电脑体检（示例数据）" },
  uk: {
    "remove": "**Щоб видалити програму:** вимкни запуск разом із Windows у розділі «Параметри», клацни правою кнопкою миші її піктограму та вибери «Вийти», а потім видали файл. Після цього нічого не працюватиме у фоновому режимі. Твої налаштування зберігаються в `%LOCALAPPDATA%\\RustyManager`; за потреби цю папку також можна видалити.",
    "name": "Українська",
    "line": "Альтернатива Microsoft PC Manager, написана мовою Rust і розроблена так, щоб використовувати лише частину оперативної пам’яті.",
    "only": "**Завантажуй RustyManager лише зі сторінки [Releases](https://github.com/iagoesteevezz/rustyManager/releases) цього репозиторію.** Поруч із кожним файлом GitHub показує його контрольну суму SHA-256.",
    "downloads": "Завантаження",
    "memory": "оперативної пам’яті в режимі очікування",
    "process": "процес",
    "processes": "процеси",
    "disk": "на диску",
    "get": "Завантажити",
    "does": "Можливості",
    "look": "Дев’ять мов, світла й темна теми. Нові версії можна знаходити, перевіряти та встановлювати в розділі «Параметри».",
    "check": "GitHub збирає кожен випуск із цього вихідного коду. Щоб перевірити завантажений файл:",
    "help": "Щось не працює або маєш ідею? [Повідом про це](https://github.com/iagoesteevezz/rustyManager/issues/new/choose) зручною для тебе мовою.",
    "build": "Зібрати програму",
    "with": "Потрібні Rust із набором інструментів `stable-x86_64-pc-windows-gnullvm` та [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw). У Git Bash виконай:",
    "changes": "Історія змін",
    "version": "Остання версія",
    "shots": "Головна сторінка, сховище та перевірка ПК, прикладові дані"
  },
};
const REPO = "https://github.com/iagoesteevezz/rustyManager", WEB = "https://rustymanager.iagoestevez.com/";
const file = code => code === "en" ? "README.md" : `docs/readme/README.${code}.md`;
const plain = text => text.replace(/<code>(.*?)<\/code>/g, "`$1`").replace(/<b>(.*?)<\/b>/g, "**$1**");
const badge = (label, message, color, logo = "") => `https://img.shields.io/badge/${encodeURIComponent(label.replace(/-/g, "--"))}-${encodeURIComponent(message.replace(/-/g, "--"))}-${color}?labelColor=101a3d${logo}`;

for (const [code, m] of Object.entries(MORE)) {
  const t = TEXT[code] ?? en, up = code === "en" ? "" : "../../", [here, size] = [n => up + n, n => (["en", "ja", "zh-CN"].includes(code) ? n : n.replace(".", ",")) + ({ fr: " Mo", uk: " МБ" }[code] ?? " MB")];
  const langs = Object.entries(MORE).map(([c, x]) => c === code ? `<b>${x.name}</b>` : `<a href="${here(file(c)).replace("../../docs/readme/", "")}">${x.name}</a>`).join(" ·\n  ");
  const cell = (big, what, other) => `    <td align="center" width="33%"><h3>${big}</h3>${what}<br><sub>PC Manager: ${other}</sub></td>`;
  fs.writeFileSync(root + file(code), `<!-- Written by docs/readme/make.js -->
<p align="center">
  ${langs}
</p>

<a href="${WEB}${code === "en" ? "" : "?lang=" + code}"><img alt="RustyManager" src="${here("docs/site/share.jpg")}" width="100%"></a>

<h1 align="center">${t.h1}</h1>

<p align="center"><b>${m.line}</b></p>

<p align="center">${t.pitch.replace(/^.*?(\. |。)/, "")}</p>

<table align="center">
  <tr>
${cell(size("2.1"), m.memory, size("241"))}
${cell("1", m.process, `3 ${m.processes}`)}
${cell(size("1.9"), m.disk, size("207"))}
  </tr>
</table>

<p align="center"><sub>${t.mem_note}</sub></p>

<p align="center">
  <a href="${REPO}/releases/latest"><img alt="${m.version}" src="https://img.shields.io/github/v/release/iagoesteevezz/rustyManager?label=${encodeURIComponent(m.version)}&labelColor=101a3d&color=f0581f"></a>
  <a href="${REPO}/releases"><img alt="${m.downloads}" src="https://img.shields.io/github/downloads/iagoesteevezz/rustyManager/total?label=${encodeURIComponent(m.downloads)}&labelColor=101a3d&color=2348e8"></a>
  <img alt="Windows 11, x64 and ARM64" src="${badge("Windows 11", "x64 | ARM64", "2348e8")}">
  <img alt="Rust" src="${badge("Rust", "2024", "2348e8", "&logo=rust")}">
  <a href="${here("LICENSE")}"><img alt="MIT" src="${badge("license", "MIT", "2348e8")}"></a>
</p>

<p align="center">
  <a href="${REPO}/releases/latest"><img alt="${t.download}" src="https://img.shields.io/badge/${encodeURIComponent(t.download)}-f0581f?style=for-the-badge"></a>
  <a href="${WEB}${code === "en" ? "" : "?lang=" + code}"><img alt="rustymanager.iagoestevez.com" src="https://img.shields.io/badge/rustymanager.iagoestevez.com-2348e8?style=for-the-badge"></a>
  <br>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="${t.sponsor}" src="https://img.shields.io/badge/${encodeURIComponent(t.sponsor.replace(/-/g, "--"))}-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="${t.coffee}" src="https://img.shields.io/badge/${encodeURIComponent(t.coffee.replace(/-/g, "--"))}-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <a href="https://rustyard.store/apps/rustymanager/"><img alt="Listed on Rustyard" src="https://rustyard.store/badge.svg"></a>
</p>

<p align="center">
  <img alt="${m.shots}" src="${here(`docs/site/home-${code}.webp`)}" width="32%">
  <img alt="" src="${here(`docs/site/storage-${code}.webp`)}" width="32%">
  <img alt="" src="${here(`docs/site/health-${code}.webp`)}" width="32%">
</p>
<p align="center"><sub>${m.shots}</sub></p>

## ${m.does}

${t.groups.map(([title, text, list]) => `- **${title}.** ${text}<br><sub>${list.join(" · ")}</sub>`).join("\n")}

${m.look}

## ${t.care_h}

${[1, 2, 3, 4, 5].map(n => `- **${t["c" + n]}.** ${t[`c${n}p`]}`).join("\n")}

## ${m.get}

${[1, 2, 3].map(n => `${n}. ${plain(t["step_" + n])}`).join("\n")}

> [!NOTE]
> ${plain(t.warn)}

> [!IMPORTANT]
> ${m.only}

${m.check}

\`\`\`sh
gh attestation verify RustyManager-0.4.0-x64.exe -R iagoesteevezz/rustyManager
\`\`\`

${m.remove}

${m.help}

## ${m.build}

${m.with}

\`\`\`sh
. ./env.sh
cargo build --release --locked
cargo test --locked
\`\`\`

---

[${m.changes}](${here("CHANGELOG.md")}) · [MIT](${here("LICENSE")})

<sub>${t.legal}</sub>
`);
}
