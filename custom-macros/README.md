# custom-macros

Macros de mouse e teclado **por jogo**, leves e dentro das regras. O design completo está em [docs/DESIGN.md](docs/DESIGN.md).

## Estrutura

```
core/       formato dos perfis, validação, risco e protocolo IPC (compartilhado)
engine/     motor em Rust: hooks, bandeja, execução (sempre rodando, ~7 MB)
ui/         editor em Tauri 2 + React (abre só quando você vai editar)
profiles/   um arquivo .toml por jogo
docs/       design e decisões
```

## Requisitos (Windows)

1. **Visual Studio Build Tools** com a carga de trabalho "Desenvolvimento para desktop com C++" (linker MSVC)
2. **Rust** via rustup (toolchain `stable-x86_64-pc-windows-msvc`)
3. **Node.js LTS** (só para compilar o editor)

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install Rustlang.Rustup
winget install OpenJS.NodeJS.LTS
```

> **Smart App Control:** com ele ligado, o Windows bloqueia executáveis sem assinatura, inclusive os que o Cargo gera para compilar. No PC de desenvolvimento, desligue o SAC (Segurança do Windows → Controle de aplicativos e do navegador). Ele não aceita exceções.
>
> **Antivírus de terceiros (ex.: Kaspersky):** podem bloquear os executáveis auxiliares do build ("Acesso negado", os error 5). O `Cargo.toml` da raiz já gera esses auxiliares sem `strip` no release (`[profile.release.build-override]`), o que resolveu o problema com o Kaspersky. Se voltar a acontecer, apague `target\release\build\<pacote>` e adicione a pasta `target\` às exclusões do antivírus.

## Compilar

```powershell
# Motor
cargo build --release -p macro-engine            # target\release\macro-engine.exe

# Editor (gera a interface e embute no .exe)
cd ui; npm install; npx tauri build --no-bundle  # target\release\custom-macros-ui.exe

# Desenvolvimento do editor com recarga ao vivo
cd ui; npx tauri dev

# Testes
cargo test --workspace
```

O motor e o editor ficam na mesma pasta (`target\release`): o menu da bandeja abre o editor, e o editor inicia o motor.

## Usar

O motor roda só na bandeja do Windows. O log fica em `%LOCALAPPDATA%\custom-macros\engine.log`.

### Ícone na bandeja
| Cor | Significado |
|---|---|
| 🟢 verde | Perfil ativo (jogo em foco) |
| 🔵 azul | Macros ligadas, nenhum perfil para o programa em foco |
| ⚪ cinza | Macros desligadas (Ctrl+Alt+F12) |

Clique no ícone para abrir o menu: abrir o editor, ligar/desligar macros, recarregar perfis, abrir a pasta de perfis, abrir o log, iniciar com o Windows e sair.

### Editor
A interface fala em frases, não em campos técnicos, e mostra só o que importa em cada momento.
- **Jogos** na lateral. Um ponto verde marca o jogo em uso agora. Embaixo fica o cartão do motor: ligar/desligar as macros, ou "Iniciar" se ele estiver parado.
- **Adicionar jogo:** abra o jogo e escolha a janela dele na lista. Também dá para digitar o executável.
- **Página do jogo:** cada atalho aparece numa linha, como `Lateral de trás → F`. O interruptor liga e desliga o atalho e salva na hora.
- **Novo atalho / editar:** "Quando eu apertar" (aperte a tecla ou o botão) → "O jogo recebe": **Outra tecla** ou **Uma sequência**. Na sequência, cada passo tem uma linha ("Apertar E", "Esperar 120 ms", "Clicar em 50%, 40% da janela"). Os passos podem ser arrastados, gravados ou fixados numa posição do jogo.
- **Regras do jogo** (em Configurações): "Só trocas simples" (recomendado) ou "Trocas e sequências". Um atalho que passa das regras aparece como *Bloqueado pelas regras* e o motor o ignora.
- Tudo é validado com o mesmo código do motor antes de gravar o `.toml`. O motor recarrega sozinho.

Os perfis também podem ser editados à mão: o motor e o editor percebem a mudança.

## Atalhos do motor

| Atalho | Ação |
|---|---|
| `Ctrl+Alt+F12` | Liga/desliga todas as macros (emergência) |
| `Ctrl+Alt+F11` | Confirma a captura de posição pedida pelo editor (`Esc` cancela) |
| Menu da bandeja → Sair | Encerra o motor |
| `Ctrl+C` no console (só debug) | Encerra o motor |

## Testar sem jogo

1. Rode o motor e abra o **Bloco de Notas**. O log deve mostrar `Perfil ativo: Teste (Bloco de Notas)`.
2. **Lateral de trás:** funciona como Enter.
3. **Lateral da frente:** digita `ok` e dá Enter.
4. **F8:** clica no centro da janela.
5. **Ctrl+Alt+F12:** desliga tudo. Os botões voltam ao comportamento normal.
6. Troque para outra janela: o log mostra `macros inativas`, e nada é alterado.
