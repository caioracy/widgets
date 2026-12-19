using System.Drawing.Drawing2D;
using System.Globalization;

namespace PcMonitor;

/// <summary>
/// The expanded panel shown when the tray icon is clicked. Fully owner-drawn, no child controls.
/// Created on click and disposed when it loses focus, so it costs nothing while closed.
/// </summary>
internal sealed class PopupForm : Form
{
    private const int W = 312, Pad = 12, HeaderH = 28, CardH = 110, Gap = 8, FooterH = 22;
    private const int MinMaxH = 14;           // extra row under the temperature on the CPU and GPU cards
    private const int TempCardH = CardH + MinMaxH;

    private readonly Sampler _sampler;
    private readonly bool _cpuTempHint;
    private static readonly CultureInfo Br = CultureInfo.GetCultureInfo("pt-BR");

    private Font _fTitle = null!, _fSmall = null!, _fBig = null!, _fMid = null!;
    private float _s = 1f;

    public PopupForm(Sampler sampler, bool cpuTempHint)
    {
        _sampler = sampler;
        _cpuTempHint = cpuTempHint;

        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        TopMost = true;
        StartPosition = FormStartPosition.Manual;
        AutoScaleMode = AutoScaleMode.None;
        BackColor = Theme.Background;
        KeyPreview = true;
        Text = "PC Monitor";
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.UserPaint, true);

        BuildFonts();
        _sampler.Updated += OnUpdated;
    }

    protected override CreateParams CreateParams
    {
        get
        {
            var cp = base.CreateParams;
            cp.ExStyle |= 0x80;        // WS_EX_TOOLWINDOW: keep out of Alt+Tab
            cp.ClassStyle |= 0x20000;  // CS_DROPSHADOW
            return cp;
        }
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        Native.StyleWindow(Handle, Theme.Border);
    }

    /// <summary>Shows the panel next to the tray, on whichever side the taskbar is.</summary>
    public void ShowNear(Point anchor)
    {
        var screen = Screen.FromPoint(anchor);
        var wa = screen.WorkingArea;
        var b = screen.Bounds;

        // Size for the DPI of the target monitor before placing it.
        _s = DpiOf(screen) / 96f;
        BuildFonts();
        var size = new Size(Px(W), Px(TotalHeight()));
        int m = Px(10);

        int x = Math.Clamp(anchor.X - size.Width / 2, wa.Left + m, wa.Right - size.Width - m);
        int y = wa.Bottom - size.Height - m;
        if (wa.Top > b.Top) y = wa.Top + m;                                   // taskbar on top
        else if (wa.Left > b.Left) { x = wa.Left + m; y = Math.Clamp(anchor.Y - size.Height / 2, wa.Top + m, wa.Bottom - size.Height - m); }
        else if (wa.Right < b.Right) { x = wa.Right - size.Width - m; y = Math.Clamp(anchor.Y - size.Height / 2, wa.Top + m, wa.Bottom - size.Height - m); }

        Bounds = new Rectangle(new Point(x, y), size);
        Show();
        Activate();
        Native.SetForegroundWindow(Handle);
    }

    private static int DpiOf(Screen screen)
    {
        try
        {
            var hMon = MonitorFromPoint(new POINT { X = screen.Bounds.Left + 1, Y = screen.Bounds.Top + 1 }, 2);
            return GetDpiForMonitor(hMon, 0, out uint dx, out _) == 0 ? (int)dx : 96;
        }
        catch { return 96; }
    }

    [System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]
    private struct POINT { public int X, Y; }
    [System.Runtime.InteropServices.DllImport("user32.dll")] private static extern IntPtr MonitorFromPoint(POINT pt, uint flags);
    [System.Runtime.InteropServices.DllImport("shcore.dll")] private static extern int GetDpiForMonitor(IntPtr hmon, int type, out uint dpiX, out uint dpiY);

    /// <summary>Diagnostics: render the panel off-screen at the given scale.</summary>
    public Bitmap RenderPreview(float scale)
    {
        _s = scale;
        BuildFonts();
        Size = new Size(Px(W), Px(TotalHeight()));
        var bmp = new Bitmap(Width, Height);
        DrawToBitmap(bmp, new Rectangle(Point.Empty, Size));
        return bmp;
    }

    private int TotalHeight() => Pad + HeaderH + 2 * TempCardH + CardH + 2 * Gap + FooterH + Pad - 4;

    protected override void OnDpiChanged(DpiChangedEventArgs e)
    {
        base.OnDpiChanged(e);
        _s = e.DeviceDpiNew / 96f;
        BuildFonts();
        Size = new Size(Px(W), Px(TotalHeight()));
        Invalidate();
    }

    private void BuildFonts()
    {
        _fTitle?.Dispose(); _fSmall?.Dispose(); _fBig?.Dispose(); _fMid?.Dispose();
        // Pixel units so we control scaling ourselves.
        _fTitle = new Font("Segoe UI Semibold", Px(13), GraphicsUnit.Pixel);
        _fSmall = new Font("Segoe UI", Px(11.5f), GraphicsUnit.Pixel);
        _fMid = new Font("Segoe UI Semibold", Px(15), GraphicsUnit.Pixel);
        _fBig = new Font("Segoe UI Semibold", Px(26), GraphicsUnit.Pixel);
    }

    private int Px(float v) => (int)Math.Round(v * _s);

    private void OnUpdated(Snapshot _) { if (Visible) Invalidate(); }

    protected override void OnDeactivate(EventArgs e)
    {
        base.OnDeactivate(e);
        Close();
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode == Keys.Escape) Close();
        base.OnKeyDown(e);
    }

    protected override void OnFormClosed(FormClosedEventArgs e)
    {
        _sampler.Updated -= OnUpdated;
        base.OnFormClosed(e);
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing) { _fTitle?.Dispose(); _fSmall?.Dispose(); _fBig?.Dispose(); _fMid?.Dispose(); }
        base.Dispose(disposing);
    }

    // ---------------------------------------------------------------- painting

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.Clear(Theme.Background);

        var snap = _sampler.Latest;
        int x = Px(Pad), w = ClientSize.Width - 2 * Px(Pad);
        int y = Px(Pad);

        // Header
        DrawText(g, "PC Monitor", _fTitle, Theme.Text, new Rectangle(x + Px(2), y, w, Px(HeaderH - 6)), TextFormatFlags.Left | TextFormatFlags.VerticalCenter);
        DrawText(g, $"a cada {_sampler.IntervalMs / 1000.0:0.#} s", _fSmall, Theme.TextDim, new Rectangle(x, y, w - Px(2), Px(HeaderH - 6)), TextFormatFlags.Right | TextFormatFlags.VerticalCenter);
        y += Px(HeaderH);

        if (snap == null)
        {
            DrawText(g, "Lendo sensores…", _fSmall, Theme.TextDim, new Rectangle(x, y, w, Px(40)), TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter);
            return;
        }

        // CPU
        var cpuParts = new List<string>();
        if (snap.CpuPower is float cp) cpuParts.Add($"Potência {cp:0} W");
        if (snap.CpuClockMin is float cmin && snap.CpuClockMax is float cmax)
            cpuParts.Add(Math.Round(cmin) == Math.Round(cmax) ? Mhz(cmax) : string.Format(Br, "{0:N0}–{1}", cmin, Mhz(cmax)));
        string cpuDetail = snap.CpuTemp == null
            ? (_cpuTempHint ? "Temperatura: precisa de admin + PawnIO" : "Temperatura indisponível")
            : string.Join("  ·  ", cpuParts);
        DrawCard(g, new Rectangle(x, y, w, Px(TempCardH)), "CPU", snap.CpuName, Theme.Cpu,
            Pct(snap.CpuLoad), Temp(snap.CpuTemp), Theme.ForTemp(snap.CpuTemp), cpuDetail, _sampler.CpuLoad,
            range: _sampler.CpuTempRange);
        y += Px(TempCardH + Gap);

        // GPU
        var gpuParts = new List<string>();
        if (snap.GpuHotSpot is float hs) gpuParts.Add($"Hot spot {hs:0}°");
        if (snap.GpuPower is float gp) gpuParts.Add($"{gp:0} W");
        if (snap.VramUsedMb is float vu && snap.VramTotalMb is float vt && vt > 0)
            gpuParts.Add(string.Format(Br, "VRAM {0:0.0} / {1:0} GB", vu / 1024, vt / 1024));
        DrawCard(g, new Rectangle(x, y, w, Px(TempCardH)), "GPU", snap.GpuName, Theme.Gpu,
            Pct(snap.GpuLoad), Temp(snap.GpuTemp), Theme.ForTemp(snap.GpuTemp), string.Join("  ·  ", gpuParts), _sampler.GpuLoad,
            range: _sampler.GpuTempRange, titleRight: snap.GpuClock is float gc ? Mhz(gc) : "");
        y += Px(TempCardH + Gap);

        // RAM
        DrawCard(g, new Rectangle(x, y, w, Px(CardH)), "Memória", "", Theme.Ram,
            Pct(snap.RamLoad), string.Format(Br, "{0:0.0} GB", snap.RamUsedGb), Theme.Text,
            string.Format(Br, "Em uso {0:0.0} GB de {1:0.0} GB", snap.RamUsedGb, snap.RamTotalGb), _sampler.RamLoad,
            rightIsSmall: true,
            titleRight: snap.RamSpeed is int mts ? (snap.RamType is { } rt ? $"{rt}  ·  " : "") + $"{mts} MT/s" : "");
        y += Px(CardH);

        // Footer
        DrawText(g, "Botão direito no ícone: opções", _fSmall, Theme.TextDim,
            new Rectangle(x, y, w, Px(FooterH)), TextFormatFlags.HorizontalCenter | TextFormatFlags.Bottom);
    }

    private void DrawCard(Graphics g, Rectangle r, string title, string subtitle, Color accent,
        string big, string right, Color rightColor, string detail, Series history, bool rightIsSmall = false,
        MinMax? range = null, string titleRight = "")
    {
        // Cards with a min/max row are taller: everything below the big numbers moves down.
        int extra = range != null ? Px(MinMaxH) : 0;

        using (var path = Theme.RoundRect(r, Px(8)))
        using (var b = new SolidBrush(Theme.Card))
            g.FillPath(b, path);

        int ix = r.X + Px(12), iw = r.Width - Px(24);

        // Title row: dot + name + model
        int ty = r.Y + Px(9);
        using (var dot = new SolidBrush(accent))
            g.FillEllipse(dot, ix, ty + Px(5), Px(8), Px(8));
        var titleRect = new Rectangle(ix + Px(14), ty, iw - Px(14), Px(18));
        DrawText(g, title, _fTitle, Theme.Text, titleRect, TextFormatFlags.Left | TextFormatFlags.VerticalCenter);
        int tw = TextRenderer.MeasureText(g, title, _fTitle, Size.Empty, TextFormatFlags.NoPadding).Width;

        // Optional small text at the right end of the title row (clock, RAM speed); the model name gives way to it.
        int rw = 0;
        if (titleRight.Length > 0)
        {
            rw = TextRenderer.MeasureText(g, titleRight, _fSmall, Size.Empty, TextFormatFlags.NoPadding).Width + Px(10);
            DrawText(g, titleRight, _fSmall, Theme.TextDim, new Rectangle(ix, ty, iw, Px(18)),
                TextFormatFlags.Right | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);
        }
        if (subtitle.Length > 0)
            DrawText(g, subtitle, _fSmall, Theme.TextDim,
                new Rectangle(titleRect.X + tw + Px(8), ty, titleRect.Width - tw - Px(8) - rw, Px(18)),
                TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis);

        // Big numbers
        int by = r.Y + Px(28);
        DrawText(g, big, _fBig, Theme.Text, new Rectangle(ix, by, iw / 2, Px(34)), TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);
        DrawText(g, right, rightIsSmall ? _fMid : _fBig, rightColor, new Rectangle(ix + iw / 2, by, iw - iw / 2, Px(34)), TextFormatFlags.Right | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);

        // Lowest and highest temperature since the app started, small, under the current one.
        if (range is { Min: float min, Max: float max })
            DrawText(g, $"mín: {min:0}°   máx: {max:0}°", _fSmall, Theme.TextDim,
                new Rectangle(ix + iw / 2, r.Y + Px(61), iw - iw / 2, Px(MinMaxH)),
                TextFormatFlags.Right | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);

        // Sparkline (last 60 samples of load, 0–100 %)
        var spark = new Rectangle(ix, r.Y + Px(66) + extra, iw, Px(22));
        DrawSparkline(g, spark, history, accent);

        // Detail line
        if (detail.Length > 0)
            DrawText(g, detail, _fSmall, Theme.TextDim, new Rectangle(ix, r.Y + Px(90) + extra, iw, Px(16)),
                TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis);
    }

    private void DrawSparkline(Graphics g, Rectangle r, Series s, Color color)
    {
        using (var track = Theme.RoundRect(r, Px(4)))
        using (var tb = new SolidBrush(Theme.Track))
            g.FillPath(tb, track);

        if (s.Count < 2) return;

        float step = (float)r.Width / (s.Capacity - 1);
        int offset = s.Capacity - s.Count; // right-align so the newest sample sits at the right edge
        var pts = new List<PointF>(s.Count);
        for (int i = 0; i < s.Count; i++)
        {
            float v = s[i];
            if (float.IsNaN(v)) continue;
            v = Math.Clamp(v, 0, 100);
            pts.Add(new PointF(r.X + (offset + i) * step, r.Bottom - 1 - v / 100f * (r.Height - 2)));
        }
        if (pts.Count < 2) return;

        var state = g.Save();
        using (var clip = Theme.RoundRect(r, Px(4))) g.SetClip(clip);

        using (var area = new GraphicsPath())
        {
            area.AddLines(pts.ToArray());
            area.AddLine(pts[^1], new PointF(pts[^1].X, r.Bottom));
            area.AddLine(new PointF(pts[^1].X, r.Bottom), new PointF(pts[0].X, r.Bottom));
            area.CloseFigure();
            using var fill = new SolidBrush(Color.FromArgb(55, color));
            g.FillPath(fill, area);
        }
        using (var pen = new Pen(color, Math.Max(1f, 1.5f * _s)) { LineJoin = LineJoin.Round })
            g.DrawLines(pen, pts.ToArray());

        g.Restore(state);
    }

    private static void DrawText(Graphics g, string text, Font font, Color color, Rectangle r, TextFormatFlags flags)
        => TextRenderer.DrawText(g, text, font, r, color, flags | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine);

    private static string Pct(float? v) => v is float f ? $"{f:0}%" : "—";
    private static string Temp(float? v) => v is float f ? $"{f:0}°C" : "—";
    private static string Mhz(float v) => string.Format(Br, "{0:N0} MHz", v);
}
