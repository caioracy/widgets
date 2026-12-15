namespace PcMonitor;

internal static class Program
{
    [STAThread]
    private static int Main(string[] args)
    {
        // Diagnostics: PcMonitor.exe --dump [file]  → writes every sensor LibreHardwareMonitor sees.
        if (args.Length > 0 && args[0] == "--dump")
        {
            using var reader = new HardwareReader();
            string text = $"Elevated: {Native.IsElevated()}\n" +
                          $"PawnIO installed: {SafePawnIo()}\n\n" + reader.Dump();
            File.WriteAllText(args.Length > 1 ? args[1] : "sensors.txt", text);
            return 0;
        }

        // Diagnostics: PcMonitor.exe --preview out.png  → samples for a few seconds, renders the panel + tray icons.
        if (args.Length > 1 && args[0] == "--preview")
        {
            ApplicationConfiguration.Initialize();
            using var reader = new HardwareReader();
            using var ctx = new WindowsFormsSynchronizationContext();
            SynchronizationContext.SetSynchronizationContext(ctx);
            using var sampler = new Sampler(reader, 250);
            var timer = new System.Windows.Forms.Timer { Interval = 6000 };
            timer.Tick += (_, _) =>
            {
                timer.Stop();
                using var form = new PopupForm(sampler, cpuTempHint: true);
                using var panel = form.RenderPreview(1.5f);
                using var sheet = new Bitmap(panel.Width + 140, panel.Height);
                using (var g = Graphics.FromImage(sheet))
                {
                    g.Clear(Color.FromArgb(90, 90, 96));
                    g.DrawImage(panel, 0, 0);
                    int y = 10;
                    foreach (var (t, c) in new[] { ("54", Theme.Ok), ("78", Theme.Warm), ("91", Theme.Hot), ("100", Theme.Ok), ("8", Theme.Ok) })
                    {
                        using var i16 = TrayIconRenderer.Render(t, c, 16);
                        using var i24 = TrayIconRenderer.Render(t, c, 24);
                        g.DrawIcon(i16, panel.Width + 20, y + 4);
                        g.DrawIcon(i24, panel.Width + 50, y);
                        using var big = i24.ToBitmap();
                        g.InterpolationMode = System.Drawing.Drawing2D.InterpolationMode.NearestNeighbor;
                        g.DrawImage(big, panel.Width + 84, y, 48, 48);
                        y += 60;
                    }
                }
                sheet.Save(args[1], System.Drawing.Imaging.ImageFormat.Png);
                Application.ExitThread();
            };
            timer.Start();
            Application.Run();
            return 0;
        }

        // Installer: PcMonitor.exe --startup on|off  → creates or removes the logon task (same one as the menu).
        if (args.Length > 1 && args[0] == "--startup")
            return (args[1] == "on" ? Startup.Enable() : Startup.Disable()) ? 0 : 1;

        using var mutex = new Mutex(true, @"Local\PcMonitor.SingleInstance", out bool first);
        if (!first)
        {
            // When restarting as admin, the old instance is still shutting down: wait for it.
            bool restarting = args.Contains("--after-restart");
            try
            {
                if (!restarting || !mutex.WaitOne(TimeSpan.FromSeconds(10))) return 0;
            }
            catch (AbandonedMutexException) { /* previous instance exited: we own it now */ }
        }

        ApplicationConfiguration.Initialize();
#pragma warning disable WFO5001 // dark mode may still be flagged "experimental"; it works fine for menus
        Application.SetColorMode(SystemColorMode.Dark);
#pragma warning restore WFO5001
        Application.Run(new TrayApp());
        return 0;
    }

    private static bool SafePawnIo()
    {
        try { return LibreHardwareMonitor.PawnIo.PawnIo.IsInstalled; } catch { return false; }
    }
}
