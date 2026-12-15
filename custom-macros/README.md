# custom-macros

Macros de mouse e teclado **por jogo**, leves e dentro das regras. O design completo está em [docs/DESIGN.md](docs/DESIGN.md).

## Estrutura

```
engine/     motor em Rust (hooks, perfis, execução)
profiles/   um arquivo .toml por jogo
docs/       design e decisões
```

## Requisitos (Windows)

1. **Visual Studio Build Tools** com a carga de trabalho "Desenvolvimento para desktop com C++" (fornece o linker MSVC)
2. **Rust** via rustup (toolchain `stable-x86_64-pc-windows-msvc`)

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install Rustlang.Rustup
```

> **Smart App Control:** com ele ligado, o Windows bloqueia executáveis sem assinatura, inclusive os que o Cargo gera para compilar. No PC de desenvolvimento, desligue o SAC (Segurança do Windows → Controle de aplicativos e do navegador). Ele não aceita exceções.

## Rodar

```powershell
cargo run -p macro-engine            # debug, com console de log; usa ./profiles
cargo run -p macro-engine -- C:\outro\caminho\profiles
cargo build --release                # target\release\macro-engine.exe (sem console)
```

A versão release roda só na bandeja do Windows. O log fica em `%LOCALAPPDATA%\custom-macros\engine.log`.

### Ícone na bandeja
| Cor | Significado |
|---|---|
| 🟢 verde | Perfil ativo (jogo em foco) |
| 🔵 azul | Macros ligadas, nenhum perfil para o programa em foco |
| ⚪ cinza | Macros desligadas (Ctrl+Alt+F12) |

Clique no ícone para abrir o menu: ligar/desligar macros, recarregar perfis, abrir a pasta de perfis, abrir o log, iniciar com o Windows e sair.

Os perfis são **recarregados sozinhos** quando você salva um `.toml`. Se algum arquivo tiver erro, aparece um aviso na bandeja e os detalhes ficam no log.

## Testar sem jogo

1. Rode o motor e abra o **Bloco de Notas**. O log deve mostrar `Perfil ativo: Teste (Bloco de Notas)`.
2. **Lateral de trás:** funciona como Enter.
3. **Lateral da frente:** digita `ok` e dá Enter.
4. **F8:** clica no centro da janela.
5. **Ctrl+Alt+F12:** desliga tudo. Os botões voltam ao comportamento normal.
6. Troque para outra janela: o log mostra `macros inativas`, e nada é alterado.

## Atalhos do motor

| Atalho | Ação |
|---|---|
| `Ctrl+Alt+F12` | Liga/desliga todas as macros (emergência) |
| Menu da bandeja → Sair | Encerra o motor |
| `Ctrl+C` no console (só debug) | Encerra o motor |
