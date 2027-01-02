<!-- Written by docs/readme/make.js -->
<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.it.md">Italiano</a> ·
  <b>Português (Brasil)</b> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.uk.md">Українська</a>
</p>

<a href="https://rustymanager.iagoestevez.com/?lang=pt-BR"><img alt="RustyManager" src="../../docs/site/share.jpg" width="100%"></a>

<h1 align="center">Seu PC bem cuidado, com 2,1&nbsp;MB.</h1>

<p align="center"><b>Uma alternativa ao Microsoft PC Manager, escrita em Rust para usar uma fração da memória.</b></p>

<p align="center">Ele limpa o disco, libera memória, gerencia os apps e fica de olho na inicialização e na proteção. No resto do tempo, espera ao lado do relógio.</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><h3>2,1 MB</h3>de memória enquanto espera<br><sub>PC Manager: 241 MB</sub></td>
    <td align="center" width="33%"><h3>1</h3>processo<br><sub>PC Manager: 3 processos</sub></td>
    <td align="center" width="33%"><h3>1,9 MB</h3>no disco<br><sub>PC Manager: 207 MB</sub></td>
  </tr>
</table>

<p align="center"><sub>Medido ao mesmo tempo em um PC com Windows 11, sem janelas abertas e com as funções automáticas do RustyManager desativadas. PC Manager 3.23.5.</sub></p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/rustyManager/releases/latest"><img alt="Versão mais recente" src="https://img.shields.io/github/v/release/iagoesteevezz/rustyManager?label=Vers%C3%A3o%20mais%20recente&labelColor=101a3d&color=f0581f"></a>
  <a href="https://github.com/iagoesteevezz/rustyManager/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/iagoesteevezz/rustyManager/total?label=Downloads&labelColor=101a3d&color=2348e8"></a>
  <img alt="Windows 11, x64 and ARM64" src="https://img.shields.io/badge/Windows%2011-x64%20%7C%20ARM64-2348e8?labelColor=101a3d">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-2348e8?labelColor=101a3d&logo=rust">
  <a href="../../LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-2348e8?labelColor=101a3d"></a>
</p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/rustyManager/releases/latest"><img alt="Baixar para Windows" src="https://img.shields.io/badge/Baixar%20para%20Windows-f0581f?style=for-the-badge"></a>
  <a href="https://rustymanager.iagoestevez.com/?lang=pt-BR"><img alt="rustymanager.iagoestevez.com" src="https://img.shields.io/badge/rustymanager.iagoestevez.com-2348e8?style=for-the-badge"></a>
  <br>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="Apoiar" src="https://img.shields.io/badge/Apoiar-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="Me pague um café" src="https://img.shields.io/badge/Me%20pague%20um%20caf%C3%A9-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <a href="https://rustyard.store/apps/rustymanager/"><img alt="Listed on Rustyard" src="https://rustyard.store/badge.svg"></a>
</p>

<p align="center">
  <img alt="Início, Armazenamento e Verificação do PC, com dados de exemplo" src="../../docs/site/home-pt-BR.webp" width="32%">
  <img alt="" src="../../docs/site/storage-pt-BR.webp" width="32%">
  <img alt="" src="../../docs/site/health-pt-BR.webp" width="32%">
</p>
<p align="center"><sub>Início, Armazenamento e Verificação do PC, com dados de exemplo</sub></p>

## O que faz

- **Num relance.** A memória em uso, os temporários antigos e o que fazer com eles.<br><sub>Verificação do PC · Impulso · Impulso automático · Tempo em cada app</sub>
- **Armazenamento.** Veja o que ocupa o disco e abra espaço.<br><sub>Limpeza profunda · O que ocupa o disco · Arquivos grandes · Arquivos duplicados · Arquivos baixados</sub>
- **Apps.** O que está aberto, o que inicia com o Windows e o que você não usa mais.<br><sub>Processos · Apps de inicialização · Desinstalar apps · O que eles deixam</sub>
- **Proteção.** O estado do Windows, e por que a Internet não funciona.<br><sub>Verificação de vírus · Windows Update · Teste de conexão · Teste de velocidade · Drivers · Pop-ups · Barra de tarefas</sub>
- **Ferramentas.** Coisas pequenas, sempre à mão.<br><sub>Capturar a tela · Ler texto da tela · Barra na área de trabalho · Recursos para o texto escolhido · Seus próprios links</sub>

Em nove idiomas, claro e escuro. As novas versões são buscadas, verificadas e instaladas nas configurações.

## Ele olha. Você decide.

- **Você vê antes de apagar.** A verificação e a limpeza profunda mostram o que pode ser apagado e quanto ocupa. Nada sai até você confirmar.
- **Seus arquivos vão para a Lixeira.** Arquivos grandes, duplicados e downloads podem ser recuperados de lá.
- **Apps de inicialização são desativados, não removidos.** Ele usa a mesma chave do Gerenciador de Tarefas, então dá para reativá-los em qualquer um dos dois.
- **O Windows fica em paz.** Ele nunca oferece fechar os processos do Windows, e só pede administrador quando uma ação precisa.
- **Memória, sem exagero.** O impulso apaga temporários antigos e recupera a memória que os apps não estão usando. Eles pedem de volta quando precisam, e o RustyManager explica isso na primeira vez.

## Baixar

1. Baixe `RustyManager-…-x64.exe` da versão mais recente, ou o arquivo `arm64` se o seu PC tem processador ARM.
2. Abra o arquivo. Não há nada para instalar, e ele não pede administrador.
3. Para tê-lo ali todo dia, ative nas configurações a opção de iniciar com o Windows. As novas versões também são instaladas por lá.

> [!NOTE]
> O Windows pode avisar sobre um download novo: **Mais informações › Executar assim mesmo**. Sem conta, sem anúncios, sem telemetria.

> [!IMPORTANT]
> **Baixe o RustyManager somente pelas [versões](https://github.com/iagoesteevezz/rustyManager/releases) deste repositório.** O GitHub mostra o SHA-256 ao lado de cada arquivo.

O GitHub compila cada versão a partir deste código. Para verificar a sua:

```sh
gh attestation verify RustyManager-0.4.0-x64.exe -R iagoesteevezz/rustyManager
```

**Para remover:** desative o início com o Windows nas configurações, clique com o botão direito no ícone, escolha sair e exclua o arquivo. Nada continua em execução. O que você escolheu fica em `%LOCALAPPDATA%\RustyManager`, que também pode ser excluído.

Algo não funciona ou você tem uma ideia? [Conte para nós](https://github.com/iagoesteevezz/rustyManager/issues/new/choose) no idioma que preferir.

## Compilar

Rust com `stable-x86_64-pc-windows-gnullvm` e [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw). No Git Bash:

```sh
. ./env.sh
cargo build --release --locked
cargo test --locked
```

---

[Mudanças](../../CHANGELOG.md) · [MIT](../../LICENSE)

<sub>Licença MIT. O RustyManager é um projeto independente, sem vínculo com a Microsoft. Windows e PC Manager são marcas da Microsoft. As imagens mostram dados de exemplo.</sub>
