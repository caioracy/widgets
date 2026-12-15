using System.Drawing.Drawing2D;
using System.Drawing.Text;

namespace PcMonitor;

internal static class Theme
{
    public static readonly Color Background = Color.FromArgb(28, 28, 30);
    public static readonly Color Card = Color.FromArgb(38, 38, 41);
    public static readonly Color Border = Color.FromArgb(58, 58, 62);
    public static readonly Color Text = Color.FromArgb(236, 236, 238);
    public static readonly Color TextDim = Color.FromArgb(150, 150, 158);
    public static readonly Color Track = Color.FromArgb(52, 52, 56);

    public static readonly Color Cpu = Color.FromArgb(77, 163, 255);
    public static readonly Color Gpu = Color.FromArgb(118, 214, 135);
    public static readonly Color Ram = Color.FromArgb(190, 140, 255);

    public static readonly Color Ok = Color.FromArgb(236, 236, 238);
    public static readonly Color Warm = Color.FromArgb(255, 184, 48);
    public static readonly Color Hot = Color.FromArgb(255, 84, 84);

    /// <summary>Colour for a temperature: neutral, then amber, then red.</summary>
    public static Color ForTemp(float? t) => t switch
    {
        null => TextDim,
        >= 85 => Hot,
        >= 70 => Warm,
        _ => Ok,
    };

    public static Color ForLoad(float? l) => l switch
    {
        null => TextDim,
        >= 90 => Hot,
        >= 70 => Warm,
        _ => Ok,
    };

    public static GraphicsPath RoundRect(RectangleF r, float radius)
    {
        var p = new GraphicsPath();
        float d = radius * 2;
        p.AddArc(r.X, r.Y, d, d, 180, 90);
        p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        p.CloseFigure();
        return p;
    }
}

/// <summary>Draws the small tray icon: a dark rounded tile with a coloured number.</summary>
internal static class TrayIconRenderer
{
    public static Icon Render(string text, Color color, int size)
    {
        using var bmp = new Bitmap(size, size, System.Drawing.Imaging.PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
            g.Clear(Color.Transparent);

            using (var bg = Theme.RoundRect(new RectangleF(0, 0, size - 0.5f, size - 0.5f), size * 0.22f))
            using (var brush = new SolidBrush(Color.FromArgb(235, 24, 24, 26)))
                g.FillPath(brush, bg);

            // Largest bold font that fits the tile.
            float em = size * (text.Length >= 3 ? 0.56f : 0.78f);
            Font font;
            while (true)
            {
                font = new Font("Segoe UI", em, FontStyle.Bold, GraphicsUnit.Pixel);
                var sz = g.MeasureString(text, font, PointF.Empty, StringFormat.GenericTypographic);
                if ((sz.Width <= size * 0.98f && sz.Height <= size) || em < 6) break;
                font.Dispose();
                em -= 0.5f;
            }

            using (font)
            using (var fg = new SolidBrush(color))
            {
                var sz = g.MeasureString(text, font, PointF.Empty, StringFormat.GenericTypographic);
                g.DrawString(text, font, fg,
                    (size - sz.Width) / 2f,
                    (size - sz.Height) / 2f,
                    StringFormat.GenericTypographic);
            }
        }

        IntPtr h = bmp.GetHicon();
        // Clone so the managed Icon owns its own handle, then free the GDI one.
        using var tmp = Icon.FromHandle(h);
        var icon = (Icon)tmp.Clone();
        Native.DestroyIcon(h);
        return icon;
    }
}
