using System.Diagnostics;
using System.Globalization;

namespace PcMonitor;

internal sealed class TrayApp : ApplicationContext
{
    private static readonly CultureInfo Br = CultureInfo.GetCultureInfo("pt-BR");

    private readonly Settings _settings;
    private readonly HardwareReader _reader;
    private readonly Sampler _sampler;
    private readonly NotifyIcon _tray;
    private readonly bool _elevated;
    private readonly bool _pawnIoInstalled;

    private PopupForm? _popup;
    private long _popupClosedAt;
    private Icon? _icon;
    private string _iconKey = "";

    private ToolStripMenuItem _startupItem = null!;
    private readonly List<(ToolStripMenuItem item, TrayMetric metric)> _metricItems = [];
    private readonly List<(ToolStripMenuItem item, int ms)> _intervalItems = [];

    public TrayApp()
    {
        _settings = Settings.Load();
        _elevated = Native.IsElevated();
        _pawnIoInstalled = IsPawnIoInstalled();

        _tray = new NotifyIcon
        {
            Text = "PC Monitor — lendo sensores…",
            Visible = true,
            ContextMenuStrip = BuildMenu(),
        };
        SetIcon("…", Theme.TextDim);
        _tray.MouseClick += OnTrayClick;

        _reader = new HardwareReader();
        _sampler = new Sampler(_reader, _settings.IntervalMs);
        _sampler.Updated += OnUpdated;
    }

    private static bool IsPawnIoInstalled()
    {
        try { return LibreHardwareMonitor.PawnIo.PawnIo.IsInstalled; }
        catch { return false; }
    }

    /// <summary>CPU temperature needs both the PawnIO driver and an elevated process.</summary>
    private bool CpuTempNeedsSetup => !(_elevated && _pawnIoInstalled);

    // ---------------------------------------------------------------- updates

    private void OnUpdated(Snapshot s)
    {
        UpdateIcon(s);
        _tray.Text = Truncate(BuildTooltip(s), 127);
    }

    private void UpdateIcon(Snapshot s)
    {
        var metric = _settings.TrayMetric;
        // If the CPU temperature is not readable, fall back to CPU load instead of showing a dash.
        if (metric == TrayMetric.CpuTemp && s.CpuTemp == null) metric = TrayMetric.CpuLoad;

        (float? value, Color color) = metric switch
        {
            TrayMetric.CpuTemp => (s.CpuTemp, Theme.ForTemp(s.CpuTemp)),
            TrayMetric.CpuLoad => (s.CpuLoad, Theme.ForLoad(s.CpuLoad)),
            TrayMetric.GpuTemp => (s.GpuTemp, Theme.ForTemp(s.GpuTemp)),
            TrayMetric.GpuLoad => (s.GpuLoad, Theme.ForLoad(s.GpuLoad)),
            TrayMetric.RamLoad => ((float?)s.RamLoad, Theme.ForLoad(s.RamLoad)),
            _ => (null, Theme.TextDim),
        };
        // Three digits don't fit a 16 px icon legibly: 100 % shows as 99.
        string text = value is float v ? Math.Min(99, Math.Round(v)).ToString("0") : "–";
        SetIcon(text, color);
    }

    private void SetIcon(string text, Color color)
    {
        int size = SystemInformation.SmallIconSize.Width;
        string key = $"{text}|{color.ToArgb()}|{size}";
        if (key == _iconKey) return; // only redraw when what's shown changes
        _iconKey = key;

        var old = _icon;
        _icon = TrayIconRenderer.Render(text, color, size);
        _tray.Icon = _icon;
        old?.Dispose();
    }

    private static string BuildTooltip(Snapshot s)
    {
        string Temp(float? t) => t is float v ? $"  {v:0}°C" : "";
        string Pct(float? p) => p is float v ? $"{v:0}%" : "—";

        var lines = new List<string>
        {
            $"CPU  {Pct(s.CpuLoad)}{Temp(s.CpuTemp)}",
            $"GPU  {Pct(s.GpuLoad)}{Temp(s.GpuTemp)}",
            string.Format(Br, "RAM  {0:0}%  {1:0.0}/{2:0} GB", s.RamLoad, s.RamUsedGb, s.RamTotalGb),
        };
        if (s.VramUsedMb is float vu && s.VramTotalMb is float vt && vt > 0)
            lines.Add(string.Format(Br, "VRAM {0:0.0}/{1:0} GB", vu / 1024, vt / 1024));
        return string.Join("\n", lines);
    }

    private static string Truncate(string s, int max) => s.Length <= max ? s : s[..max];

    // ---------------------------------------------------------------- popup

    private void OnTrayClick(object? sender, MouseEventArgs e)
    {
        if (e.Button != MouseButtons.Left) return;

        if (_popup is { IsDisposed: false, Visible: true })
        {
            _popup.Close();
            return;
        }
        // Clicking the icon while the panel is open first deactivates (closes) it;
        // don't reopen it on that same click.
        if (Environment.TickCount64 - _popupClosedAt < 300) return;
        ShowPopup();
    }

    private void ShowPopup()
    {
        _popup = new PopupForm(_sampler, CpuTempNeedsSetup);
        _popup.FormClosed += (_, _) =>
        {
            _popupClosedAt = Environment.TickCount64;
            var p = _popup;
            _popup = null;
            // Dispose after the close message finishes.
            BeginInvokeOnUi(() => p?.Dispose());
        };
        _popup.ShowNear(Cursor.Position);
    }

    private static void BeginInvokeOnUi(Action a) =>
        SynchronizationContext.Current?.Post(_ => a(), null);

    // ---------------------------------------------------------------- menu

    private ContextMenuStrip BuildMenu()
    {
        var menu = new ContextMenuStrip { ShowImageMargin = false, ShowCheckMargin = true };

        var open = new ToolStripMenuItem("Abrir painel", null, (_, _) => ShowPopup()) { Font = new Font(menu.Font, FontStyle.Bold) };
        menu.Items.Add(open);
        menu.Items.Add(new ToolStripSeparator());

        var metricMenu = new ToolStripMenuItem("Número no ícone");
        foreach (var (label, metric) in new[]
                 {
                     ("Temperatura da CPU", TrayMetric.CpuTemp),
                     ("Uso da CPU", TrayMetric.CpuLoad),
                     ("Temperatura da GPU", TrayMetric.GpuTemp),
                     ("Uso da GPU", TrayMetric.GpuLoad),
                     ("Uso da RAM", TrayMetric.RamLoad),
                 })
        {
            var item = new ToolStripMenuItem(label, null, (_, _) =>
            {
                _settings.TrayMetric = metric;
                _settings.Save();
                _iconKey = "";
                if (_sampler.Latest is { } s) UpdateIcon(s);
            });
            _metricItems.Add((item, metric));
            metricMenu.DropDownItems.Add(item);
        }
        menu.Items.Add(metricMenu);

        var intervalMenu = new ToolStripMenuItem("Atualizar a cada");
        foreach (int ms in new[] { 1000, 2000, 5000 })
        {
            var item = new ToolStripMenuItem($"{ms / 1000} s", null, (_, _) =>
            {
                _settings.IntervalMs = ms;
                _settings.Save();
                _sampler.IntervalMs = ms;
            });
            _intervalItems.Add((item, ms));
            intervalMenu.DropDownItems.Add(item);
        }
        menu.Items.Add(intervalMenu);
        menu.Items.Add(new ToolStripSeparator());

        _startupItem = new ToolStripMenuItem("Iniciar com o Windows", null, (_, _) => ToggleStartup());
        menu.Items.Add(_startupItem);

        if (!_elevated)
            menu.Items.Add(new ToolStripMenuItem("Reiniciar como administrador", null, (_, _) => RestartElevated()));

        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add(new ToolStripMenuItem("Sair", null, (_, _) => ExitThread()));

        menu.Opening += (_, _) =>
        {
            foreach (var (item, metric) in _metricItems) item.Checked = metric == _settings.TrayMetric;
            foreach (var (item, ms) in _intervalItems) item.Checked = ms == _settings.IntervalMs;
            _startupItem.Checked = Startup.IsEnabled();
        };
        return menu;
    }

    private void ToggleStartup()
    {
        bool wasOn = _startupItem.Checked;
        bool ok = wasOn ? Startup.Disable() : Startup.Enable();
        if (!ok)
        {
            _tray.ShowBalloonTip(4000, "PC Monitor",
                wasOn ? "Não foi possível remover da inicialização." : "Não foi possível configurar a inicialização (é preciso aceitar o aviso do Windows).",
                ToolTipIcon.Warning);
        }
    }

    private void RestartElevated()
    {
        try
        {
            Process.Start(new ProcessStartInfo(Environment.ProcessPath!, "--after-restart")
            {
                UseShellExecute = true,
                Verb = "runas",
            });
        }
        catch (System.ComponentModel.Win32Exception)
        {
            return; // UAC cancelled: keep running as is
        }
        ExitThread();
    }

    // ---------------------------------------------------------------- shutdown

    protected override void ExitThreadCore()
    {
        _popup?.Close();
        _sampler.Updated -= OnUpdated;
        _sampler.Dispose();
        _reader.Dispose();
        _tray.Visible = false;
        _tray.Dispose();
        _icon?.Dispose();
        base.ExitThreadCore();
    }
}
