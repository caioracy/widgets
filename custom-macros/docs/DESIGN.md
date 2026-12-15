# custom-macros — Documento de design

> Status: fase 3 (editor, já com a interface redesenhada) implementada · Atualizado em 2026-12-15

## 1. Objetivo

App para Windows que personaliza mouse e teclado **por jogo**, com perfis prontos, **sem ultrapassar o que cada jogo considera trapaça**. Os dois requisitos não funcionais que guiam as decisões:

- **Leve:** quase nenhum consumo de RAM ou CPU enquanto o usuário joga.
- **Rápido:** tempo das macros previsível, sem pausas de coletor de lixo e sem atrasos de `Sleep`.

## 2. Princípios de jogo limpo

1. **Toda ação tem um nível de risco calculado pelo motor**, e o autor do perfil não consegue declarar um nível menor:

   | Nível | O que é | Exemplos |
   |---|---|---|
   | 🟢 `green` | Uma entrada vira **uma** saída (troca 1:1) | Botão lateral vira tecla `F` |
   | 🟡 `yellow` | Uma entrada dispara **várias** saídas (sequência) | Clicar no time e confirmar |
   | 🔴 `red` | Reage ao estado do jogo (pixel, memória), rapid-fire, anti-recoil, mira | **O motor não implementa** |

2. **Cada perfil de jogo declara `max_risk`**, que é o nível máximo permitido naquele jogo. Atalhos acima desse nível **são bloqueados ao carregar o perfil** e aparecem no log.
3. **O app não tenta burlar anti-cheat.** Sem variação aleatória de tempo para parecer humano, sem drivers de injeção (Interception), sem fingir ser um dispositivo físico (Arduino/HID), sem ler a memória do jogo. Se um jogo bloqueia entrada gerada por software, a macro simplesmente não funciona nele, e isso está correto.
4. **Macros só ficam ativas quando o programa do perfil está em primeiro plano.** Fora dele, todo input passa sem alteração.
5. **Tecla de emergência:** `Ctrl+Alt+F12` liga e desliga tudo na hora, interrompe a sequência em andamento e solta as teclas que o motor estiver segurando.

## 3. Arquitetura

```
┌──────────────────────────────┐  \\.\pipe\custom-macros-engine ┌──────────────────────┐
│ MOTOR  (Rust, sempre ativo)  │ ◄──────────────────────────► │ EDITOR (Tauri 2 +    │
│                              │  status · toggle · reload ·  │ React, sob demanda)  │
│ thread principal:            │  pick (1 linha JSON cada)    │ jogos · atalhos ·    │
│  • hook teclado (LL)         │                              │ passos · gravador    │
│  • hook mouse (LL)           │  ambos usam o crate `core`   └──────────┬───────────┘
│                              │  (formato, validação, risco)           │ grava .toml
│                              │ ◄── watcher da pasta profiles/ ◄───────┘
│  • WinEvent de foco ─► perfil│
│        │ canal (mpsc)        │
│        ▼                     │
│ thread executora:            │
│  • SendInput (scancodes)     │
│  • timer de alta resolução   │
│ thread de log                │
└──────────────────────────────┘
```

### Decisões do motor

| Decisão | Motivo |
|---|---|
| **Rust** (`windows-sys`, sem runtime) | Sem coletor de lixo, executável pequeno, chamadas diretas à API do Windows |
| Hooks e evento de foco **na mesma thread** | O estado do perfil ativo fica em `thread_local`, sem locks no caminho mais usado |
| O hook **só decide** se bloqueia o input e manda um comando para a fila | Hooks LL lentos são removidos pelo Windows sem aviso (`LowLevelHooksTimeout`) |
| Movimento do mouse passa direto, sem processamento | É o evento mais frequente, então não pode custar nada |
| Saída marcada com `dwExtraInfo = 'MCRO'` | O motor reconhece as próprias entradas e não entra em loop |
| Teclado enviado por **scancode** | Jogos com DirectInput ou Raw Input leem scancode, não VK |
| `CreateWaitableTimerExW(HIGH_RESOLUTION)` | Espera precisa sem gastar CPU (`Sleep` erra em ~15 ms) |
| `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` | Detecta a troca de jogo por evento, sem ficar checando |
| Log enviado para uma thread própria | Escrever no console pode travar (ex.: modo QuickEdit), e isso não pode acontecer dentro do hook |
| Cliques com `at = [x, y]` em **frações da área da janela** | Funciona em qualquer resolução e no modo janela |
| Processo com DPI awareness Per-Monitor V2 | As coordenadas da janela vêm em pixels reais |
| Apenas uma sequência por vez; disparos durante uma execução são ignorados | Evita acumular macros na fila |
| Perfis lidos numa thread de vigilância (`FindFirstChangeNotificationW`, espera de 300 ms) e trocados na thread principal por mensagem | A leitura do disco (inclusive OneDrive) nunca bloqueia os hooks |
| Bandeja numa janela oculta da thread principal; menu e `Shell_NotifyIcon` só rodam com o estado livre, e os hooks usam `try_borrow` | Essas chamadas processam mensagens e podem chamar os hooks de novo (reentrância) |
| Ícones desenhados em memória (círculo com transparência) | Sem arquivos `.ico` e sem script de build |
| Mutex `Local\custom-macros-engine` checado antes de abrir o log | Uma segunda cópia não duplica os hooks nem corrompe o log |
| Release com `windows_subsystem = "windows"`, log em `%LOCALAPPDATA%\custom-macros\engine.log` | Nenhuma janela de console para o usuário |
| Início automático em `HKCU\...\Run` com `--autostart <pasta>` | Não precisa de administrador; `--autostart` não mostra o aviso de boas-vindas |

### Editor (fase 3)

| Decisão | Motivo |
|---|---|
| Crate `core` com formato, validação (`compile`), cálculo de risco e escrita do TOML | O editor valida com o **mesmo código** do motor: um perfil salvo nunca é rejeitado ao carregar |
| O editor grava o `.toml` (arquivo temporário + rename) e o motor recarrega pelo watcher | Não precisa de um comando "aplicar perfil": o arquivo é a fonte única de verdade |
| IPC por named pipe local (`PIPE_REJECT_REMOTE_CLIENTS`), uma linha JSON por pedido, uma thread por conexão | Simples, sem porta de rede aberta; uma captura demorada não trava o status |
| "Fixar posição" (captura no jogo): cursor sobre o ponto + `Ctrl+Alt+F11` (Esc cancela), sem clique | O jogo não recebe clique nenhum, e clicar na barra de tarefas não conta como captura por engano |
| Captura de teclas e botões feita no próprio WebView (`KeyboardEvent.code`, `MouseEvent.button` 0–4) | Não depende do motor; os laterais (3/4) têm a navegação "voltar/avançar" bloqueada |
| CSP restrita e permissões mínimas (`core:default` + focar janela); nada é carregado da rede | Superfície de ataque mínima |
| Instância única: abrir o editor de novo só traz a janela existente para a frente | O menu da bandeja pode ser usado à vontade |
| O formato ganhou `notes` (texto livre) | Ao salvar pelo editor, os comentários `#` do arquivo se perdem; as notas guardam essa informação |

#### Regras de interface (redesenho)

A primeira versão mostrava tudo de uma vez (timeline, selos de risco, campos do TOML) e ficou complicada. A versão atual segue estas regras:

| Regra | Como aparece |
|---|---|
| Revelação progressiva | A tela principal só lista os atalhos. Editar acontece num diálogo focado; opções raras ficam em "Avançado" |
| Linguagem comum | "Quando eu apertar → O jogo recebe", "Só trocas simples". Nada de `remap`, `max_risk` ou "nível amarelo" |
| Escolher em vez de digitar | O jogo vem da lista de janelas abertas (`list_windows`), e as teclas são capturadas apertando-as |
| Uma ação principal por tela | "Novo atalho" na página do jogo, "Salvar" nos diálogos. Excluir fica à esquerda, em vermelho discreto, e sempre pede confirmação |
| Risco só quando importa | O nível não aparece em cada linha, só o aviso *Bloqueado pelas regras* e um alerta no diálogo antes de salvar |
| Mudança direta | O interruptor de um atalho salva na hora. Não existe "alterações não salvas" na tela principal |
| Estados vazios que ensinam | Sem jogos: boas-vindas com um botão. Sem atalhos: uma sugestão de primeiro atalho |
| Visual do sistema | Tema claro/escuro do Windows, Segoe UI Variable, uma cor de destaque e verde só para "em uso" |

Consumo do editor: ~35 MB no processo mais o WebView2 (~300 MB de working set somado, contando várias vezes as páginas compartilhadas). Isso só vale enquanto a janela está aberta; o motor continua em ~7 MB.

### Limitações conhecidas
- Se o jogo roda **como administrador**, o motor também precisa rodar como administrador para receber o input (UIPI).
- `shift`, `ctrl` e `alt` significam a tecla **esquerda**. Use `rshift`, `rctrl` e `ralt` para a direita.
- Uma tecla segurada com `down` dentro de uma sequência é solta no fim da sequência.
- Salvar pelo editor reescreve o arquivo e **remove os comentários `#`**. Use o campo `notes`.
- O gravador do editor só capta o que acontece na janela do editor. Cliques gravados não têm posição; use "Fixar posição" no passo depois.

## 4. Formato dos perfis (`profiles/*.toml`)

```toml
name = "Nome do jogo"
processes = ["jogo.exe"]          # nome do executável (sem diferenciar maiúsculas)
max_risk = "green"                # green | yellow  (padrão: green)
anticheat = "descrição livre"     # informativo
notes = "texto livre"             # regras, confirmações do suporte etc.
press_ms = 15                     # tempo que tecla/clique fica pressionado (padrão 15)

[[bind]]
note = "descrição"
trigger = "mouse_x1"              # tecla ou botão que dispara
remap = "f"                       # troca 1:1 → 🟢

[[bind]]
trigger = "mouse_x2"
enabled = true                    # padrão true
sequence = [                      # sequência → 🟡
  { click = "mouse_left", at = [0.30, 0.55] },
  { wait = 150 },                 # ms (máx. 10000)
  { tap = "enter" },
  { down = "shift" }, { up = "shift" },
]
```

**Nomes aceitos:** `a`–`z`, `0`–`9`, `f1`–`f24`, `num0`–`num9`, `space`, `enter`, `esc`, `tab`, `backspace`, `shift`/`rshift`, `ctrl`/`rctrl`, `alt`/`ralt`, `capslock`, setas (`up` `down` `left` `right`), `insert`, `delete`, `home`, `end`, `pageup`, `pagedown`, `mouse_left`, `mouse_right`, `mouse_middle`, `mouse_x1` (lateral de trás), `mouse_x2` (lateral da frente).

## 5. Biblioteca de jogos (notas)

### Wardogs (Steam · Bulkhead)
- Anti-cheat **comportamental com ML/IA**, treinado com 187 milhões de horas de partidas. Ban em massa de 185 mil contas antes da Season 3.
- Guias de jogadores relatam que *qualquer coisa que clique pelo jogador* conta como suspeita. Não foi possível confirmar isso em fonte oficial.
- Perfil configurado com `max_risk = "green"`. A macro de escolher time (🟡) fica **bloqueada** até haver confirmação no Discord oficial. A macro de construção com timing está **fora** do perfil.
- Executável: `WardogsClient-Win64-Shipping.exe`, confirmado pelo log do motor.

## 6. Hardware: Attack Shark X6

- Tem memória interna, configurada por um driver próprio só para Windows. **O protocolo não é público** e o mouse não está no libratbag.
- Os botões laterais aparecem como XButton1/XButton2, então **o motor funciona sem nenhuma integração**.
- Gravar na memória interna exigiria descobrir o protocolo (USBPcap + Wireshark capturando o driver oficial). O modo 2.4G pode usar um protocolo diferente do cabo. Isso fica para a fase 5, como opcional.

## 7. Assinatura de código e Smart App Control

- O **Smart App Control** do Windows 11 bloqueia executáveis sem assinatura conforme uma avaliação de reputação feita na nuvem. Em 2026-12-15, no PC de desenvolvimento (com o SAC ligado), o release da fase 1 rodou, mas o `.exe` da fase 2 e até os build scripts do Cargo foram bloqueados (evento CodeIntegrity 3077).
- Possível causa: a fase 2 junta hook de teclado, janela oculta e chave `Run` do registro. É a mesma combinação de um keylogger, então a avaliação na nuvem tende a desconfiar. Os build scripts mostram que arquivos sem reputação podem ser bloqueados mesmo sem esses recursos.
- **Para desenvolver:** desligar o SAC no PC de desenvolvimento ou usar uma VM.
- **Para distribuir:** o app **precisa ser assinado** por uma autoridade certificadora confiável (ex.: Azure Artifact Signing ou certificado OV/EV). Sem isso, usuários com SAC ligado não conseguem abrir o app. Assinar também acelera a reputação no SmartScreen.

## 8. Roteiro

| Fase | Entrega | Status |
|---|---|---|
| 1 | Motor no console: hooks, troca 1:1, sequências, perfil por processo, níveis de risco, tecla de emergência | **concluída** (testada em 2026-12-15) |
| 2 | Recarregar perfis ao salvar o arquivo, ícone na bandeja, iniciar com o Windows, executável único | **concluída** (testada em 2026-12-15): .exe de 562 KB |
| 3 | Interface Tauri + React: editor, gravador, comunicação por named pipe | **implementada**: IPC testado (todos os comandos); interface redesenhada (jogos, atalhos em frases, diálogos); editor de 4,8 MB e motor de 716 KB; falta o teste manual do editor |
| 4 | Biblioteca de jogos com perfis prontos e notas de anti-cheat; importar e exportar | — |
| 5 | (opcional) Descobrir o protocolo USB do Attack Shark X6 | — |
