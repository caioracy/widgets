# PC Monitor

Monitor leve de CPU, GPU, RAM e temperaturas que fica na bandeja do Windows.

- **Ícone:** mostra um número (por padrão, a temperatura da CPU). Fica amarelo a partir de 70 °C ou 70% de uso, e vermelho a partir de 85 °C ou 90%.
- **Passar o mouse:** resumo de CPU, GPU, RAM e VRAM.
- **Clique esquerdo:** painel com uso, temperaturas (com a mínima e a máxima desde que o app abriu) e gráfico dos últimos 60 segundos. Mostra também o clock dos núcleos da CPU (do mais lento ao mais rápido), o clock da GPU e o tipo e a velocidade da RAM em MT/s.
- **Clique direito:** escolher o número do ícone, o intervalo de atualização, iniciar com o Windows e sair.

Consumo medido: ~38 MB no Gerenciador de Tarefas e ~0,1% de CPU, atualizando a cada 2 s.

## Instalar

1. Compile (se ainda não existir `publish\PcMonitor.exe`):
   ```
   dotnet publish -c Release -r win-x64 --self-contained false -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:DebugType=none -o publish
   ```
2. Clique com o botão direito em `install.ps1` e escolha **Executar com o PowerShell**. Aceite o aviso de admin.

O script:
- instala o driver PawnIO;
- copia o app para `C:\Program Files\PcMonitor`;
- cria a tarefa "PcMonitor" no Agendador de Tarefas, que abre o app como admin quando você entra no Windows, sem aviso do UAC;
- inicia o app.

Para remover, rode `uninstall.ps1`.

## Gerar instalador para outras pessoas

```
powershell -ExecutionPolicy Bypass -File build-installer.ps1
```

Gera `dist\PcMonitor-Setup-<versão>.exe` (~37 MB), um instalador comum que:
- já traz o .NET embutido (quem instala não precisa de mais nada);
- remove a versão anterior, se houver (a do instalador ou a do `install.ps1`), mantendo as configurações;
- instala o driver PawnIO, se ainda não estiver instalado;
- instala em `C:\Program Files\PcMonitor`, com atalho no Menu Iniciar;
- cria a tarefa de inicialização (opção marcada por padrão);
- aparece em "Aplicativos instalados" para desinstalar.

Precisa do Inno Setup 6: `winget install --id JRSoftware.InnoSetup -e --scope user`.
Para lançar uma nova versão, aumente `<Version>` no `PcMonitor.csproj`.

O instalador não é assinado, então o Windows mostra o aviso do SmartScreen: é só clicar em
**Mais informações → Executar assim mesmo**.

## Por que admin + PawnIO?

A temperatura do Ryzen só pode ser lida por um driver de kernel. O app usa a
[LibreHardwareMonitorLib](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor), que usa o
[PawnIO](https://pawnio.eu/). O PawnIO substitui o antigo WinRing0, que o Windows Defender bloqueia.

Sem admin ou sem o PawnIO, todo o resto continua funcionando: o uso da CPU, a GPU (temperatura, hot spot, potência e VRAM) e a RAM. A temperatura da CPU aparece como "—", e o ícone mostra o uso da CPU no lugar dela. O clock dos núcleos da CPU também precisa de admin + PawnIO.

## Diagnóstico

```
PcMonitor.exe --dump sensores.txt      # lista todos os sensores detectados
PcMonitor.exe --preview painel.png     # desenha o painel numa imagem
PcMonitor.exe --startup on|off         # liga/desliga a tarefa de inicialização (usado pelo instalador)
```

As configurações ficam em `%APPDATA%\PcMonitor\settings.json`.

## Código

| Arquivo | O que faz |
|---|---|
| `Sensors.cs` | lê os sensores numa thread de fundo e guarda o histórico |
| `TrayApp.cs` | ícone da bandeja, tooltip e menu |
| `PopupForm.cs` | painel expandido, todo desenhado à mão, sem controles |
| `Startup.cs` | liga e desliga a tarefa de inicialização pelo menu |
| `Theme.cs` | cores e desenho do ícone com o número |
