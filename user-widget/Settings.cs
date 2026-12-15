using System.Text.Json;

namespace PcMonitor;

internal enum TrayMetric { CpuTemp, CpuLoad, GpuTemp, GpuLoad, RamLoad }

internal sealed class Settings
{
    public TrayMetric TrayMetric { get; set; } = TrayMetric.CpuTemp;
    public int IntervalMs { get; set; } = 2000;

    private static readonly string Dir = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "PcMonitor");
    private static readonly string FilePath = Path.Combine(Dir, "settings.json");

    public static Settings Load()
    {
        try
        {
            if (File.Exists(FilePath))
                return JsonSerializer.Deserialize<Settings>(File.ReadAllText(FilePath)) ?? new Settings();
        }
        catch { /* corrupt file: fall back to defaults */ }
        return new Settings();
    }

    public void Save()
    {
        try
        {
            Directory.CreateDirectory(Dir);
            File.WriteAllText(FilePath, JsonSerializer.Serialize(this, new JsonSerializerOptions { WriteIndented = true }));
        }
        catch { }
    }
}
