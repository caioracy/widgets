using System.Text;
using LibreHardwareMonitor.Hardware;

namespace PcMonitor;

/// <summary>One reading of everything the app shows. Null means "sensor not available".</summary>
internal sealed record Snapshot(
    string CpuName,
    float? CpuLoad,
    float? CpuTemp,
    float? CpuPower,
    float? CpuClockMin,   // slowest and fastest core right now, MHz
    float? CpuClockMax,
    string GpuName,
    float? GpuLoad,
    float? GpuTemp,
    float? GpuHotSpot,
    float? GpuPower,
    float? GpuClock,      // MHz
    float? VramUsedMb,
    float? VramTotalMb,
    double RamUsedGb,
    double RamTotalGb,
    string? RamType,      // "DDR5"; fixed, read once from SMBIOS
    int? RamSpeed)        // configured MT/s; fixed, read once from SMBIOS
{
    public float RamLoad => RamTotalGb > 0 ? (float)(RamUsedGb / RamTotalGb * 100) : 0;
}

/// <summary>Fixed-size ring buffer of the last N samples, for the sparklines.</summary>
internal sealed class Series(int capacity)
{
    private readonly float[] _data = new float[capacity];
    private int _head, _count;

    public int Capacity => _data.Length;
    public int Count => _count;

    public void Add(float? value)
    {
        _data[_head] = value ?? float.NaN;
        _head = (_head + 1) % _data.Length;
        if (_count < _data.Length) _count++;
    }

    /// <summary>i = 0 is the oldest sample still kept.</summary>
    public float this[int i] => _data[(_head - _count + i + _data.Length) % _data.Length];
}

/// <summary>Lowest and highest value seen since the app started. In memory only.</summary>
internal sealed class MinMax
{
    public float? Min { get; private set; }
    public float? Max { get; private set; }

    public void Add(float? value)
    {
        if (value is not float v) return;
        if (Min is not float min || v < min) Min = v;
        if (Max is not float max || v > max) Max = v;
    }
}

/// <summary>Wraps LibreHardwareMonitor: opens only CPU + GPU, picks the main GPU and reads the few sensors we need.</summary>
internal sealed class HardwareReader : IDisposable
{
    private readonly Computer _computer;
    private readonly IHardware? _cpu;
    private readonly IHardware? _gpu;

    public HardwareReader()
    {
        _computer = new Computer { IsCpuEnabled = true, IsGpuEnabled = true };
        _computer.Open();

        _cpu = _computer.Hardware.FirstOrDefault(h => h.HardwareType == HardwareType.Cpu);

        // Prefer the discrete card: NVIDIA, then AMD with the most VRAM, then Intel.
        _gpu = _computer.Hardware.FirstOrDefault(h => h.HardwareType == HardwareType.GpuNvidia)
            ?? _computer.Hardware
                .Where(h => h.HardwareType == HardwareType.GpuAmd)
                .OrderByDescending(h => { h.Update(); return Find(h, SensorType.SmallData, "GPU Memory Total", "D3D Dedicated Memory Total") ?? 0; })
                .FirstOrDefault()
            ?? _computer.Hardware.FirstOrDefault(h => h.HardwareType == HardwareType.GpuIntel);

        // RAM speed doesn't change while running: read it once from the SMBIOS table the library already parsed.
        try
        {
            var stick = _computer.SMBios.MemoryDevices
                .Where(m => m.ConfiguredSpeed > 0)
                .OrderByDescending(m => m.ConfiguredSpeed)
                .FirstOrDefault();
            if (stick != null)
            {
                _ramSpeed = stick.ConfiguredSpeed;
                _ramType = stick.Type.ToString().ToUpperInvariant();
                if (!_ramType.StartsWith("DDR") && !_ramType.StartsWith("LPDDR")) _ramType = null;
            }
        }
        catch { /* no SMBIOS: just don't show it */ }
    }

    private readonly int? _ramSpeed;
    private readonly string? _ramType;

    public Snapshot Read()
    {
        UpdateTree(_cpu);
        UpdateTree(_gpu);

        var (ramUsed, ramTotal) = Native.GetMemory();
        const double GB = 1024d * 1024 * 1024;
        var (clockMin, clockMax) = CoreClocks(_cpu);

        return new Snapshot(
            CpuName: Clean(_cpu?.Name) ?? "CPU",
            CpuLoad: Find(_cpu, SensorType.Load, "CPU Total"),
            // Without the PawnIO driver (or admin) the library reports these as 0 rather than null.
            CpuTemp: Positive(Find(_cpu, SensorType.Temperature, "Core (Tctl/Tdie)", "CPU Package", "Core (Tctl)", "Core (Tdie)", "Core Max", "Core Average")),
            CpuPower: Positive(Find(_cpu, SensorType.Power, "Package", "CPU Package")),
            CpuClockMin: clockMin,
            CpuClockMax: clockMax,
            GpuName: Clean(_gpu?.Name) ?? "GPU",
            GpuLoad: Find(_gpu, SensorType.Load, "GPU Core", "D3D 3D"),
            GpuTemp: Positive(Find(_gpu, SensorType.Temperature, "GPU Core")),
            GpuHotSpot: Positive(Find(_gpu, SensorType.Temperature, "GPU Hot Spot")),
            GpuPower: Positive(Find(_gpu, SensorType.Power, "GPU Package", "GPU Power", "GPU Core")),
            GpuClock: Positive(Find(_gpu, SensorType.Clock, "GPU Core")),
            VramUsedMb: Find(_gpu, SensorType.SmallData, "GPU Memory Used", "D3D Dedicated Memory Used"),
            VramTotalMb: Find(_gpu, SensorType.SmallData, "GPU Memory Total", "D3D Dedicated Memory Total"),
            RamUsedGb: ramUsed / GB,
            RamTotalGb: ramTotal / GB,
            RamType: _ramType,
            RamSpeed: _ramSpeed);
    }

    private static float? Positive(float? v) => v > 0 ? v : null;

    /// <summary>
    /// Slowest and fastest core clock. Uses the per-core "Core #n" sensors (also "P-Core #n"/"E-Core #n" on Intel),
    /// not the "Effective" ones, which drop near zero whenever a core sleeps. Needs admin + PawnIO, like the temperature.
    /// </summary>
    private static (float? min, float? max) CoreClocks(IHardware? cpu)
    {
        if (cpu == null) return (null, null);
        float min = float.MaxValue, max = 0;
        foreach (var s in AllSensors(cpu))
        {
            if (s.SensorType != SensorType.Clock || s.Value is not float v || float.IsNaN(v) || v <= 0) continue;
            if (!s.Name.Contains("Core #", StringComparison.OrdinalIgnoreCase) || s.Name.Contains("Effective", StringComparison.OrdinalIgnoreCase)) continue;
            min = Math.Min(min, v);
            max = Math.Max(max, v);
        }
        return max > 0 ? (min, max) : (null, null);
    }

    private static void UpdateTree(IHardware? hw)
    {
        if (hw == null) return;
        hw.Update();
        foreach (var sub in hw.SubHardware) sub.Update();
    }

    private static float? Find(IHardware? hw, SensorType type, params string[] names)
    {
        if (hw == null) return null;
        foreach (var name in names)
        {
            foreach (var s in AllSensors(hw))
                if (s.SensorType == type && s.Value.HasValue && !float.IsNaN(s.Value.Value)
                    && string.Equals(s.Name, name, StringComparison.OrdinalIgnoreCase))
                    return s.Value;
        }
        return null;
    }

    private static IEnumerable<ISensor> AllSensors(IHardware hw)
    {
        foreach (var s in hw.Sensors) yield return s;
        foreach (var sub in hw.SubHardware)
            foreach (var s in sub.Sensors) yield return s;
    }

    private static string? Clean(string? name) => name?
        .Replace("(R)", "").Replace("(TM)", "").Replace("(tm)", "")
        .Replace(" 8-Core Processor", "").Replace(" Processor", "")
        .Replace("NVIDIA GeForce ", "").Replace("AMD Radeon ", "Radeon ")
        .Trim();

    /// <summary>Full sensor listing, for diagnostics (PcMonitor.exe --dump).</summary>
    public string Dump()
    {
        var sb = new StringBuilder();
        foreach (var hw in _computer.Hardware)
        {
            UpdateTree(hw);
            sb.AppendLine($"[{hw.HardwareType}] {hw.Name}");
            foreach (var s in AllSensors(hw))
                sb.AppendLine($"    {s.SensorType,-12} {s.Name,-32} {s.Value?.ToString("0.##") ?? "-"}");
        }
        sb.AppendLine("[SMBIOS memory]");
        try
        {
            foreach (var m in _computer.SMBios.MemoryDevices)
                sb.AppendLine($"    {m.DeviceLocator,-12} {m.Type,-8} {m.Size,6} MB  speed {m.Speed}  configured {m.ConfiguredSpeed} MT/s  {m.ManufacturerName} {m.PartNumber}");
        }
        catch (Exception e) { sb.AppendLine("    " + e.Message); }
        sb.AppendLine($"    -> shown as: {_ramType ?? "-"} {_ramSpeed?.ToString() ?? "-"} MT/s");
        return sb.ToString();
    }

    public void Dispose() => _computer.Close();
}

/// <summary>Reads sensors on a background thread and hands snapshots to the UI thread.</summary>
internal sealed class Sampler : IDisposable
{
    public const int HistoryLength = 60;

    private readonly HardwareReader _reader;
    private readonly SynchronizationContext _ui;
    private readonly Thread _thread;
    private readonly AutoResetEvent _wake = new(false);
    private volatile bool _stopping;
    private volatile int _intervalMs;

    public event Action<Snapshot>? Updated;
    public Snapshot? Latest { get; private set; }

    public Series CpuLoad { get; } = new(HistoryLength);
    public Series GpuLoad { get; } = new(HistoryLength);
    public Series RamLoad { get; } = new(HistoryLength);
    public Series CpuTemp { get; } = new(HistoryLength);
    public Series GpuTemp { get; } = new(HistoryLength);
    public MinMax CpuTempRange { get; } = new();
    public MinMax GpuTempRange { get; } = new();

    public Sampler(HardwareReader reader, int intervalMs)
    {
        _reader = reader;
        _intervalMs = intervalMs;
        _ui = SynchronizationContext.Current ?? new WindowsFormsSynchronizationContext();
        _thread = new Thread(Loop) { IsBackground = true, Name = "Sampler", Priority = ThreadPriority.BelowNormal };
        _thread.Start();
    }

    public int IntervalMs
    {
        get => _intervalMs;
        set { _intervalMs = value; _wake.Set(); }
    }

    private void Loop()
    {
        while (!_stopping)
        {
            Snapshot snap;
            try { snap = _reader.Read(); }
            catch { _wake.WaitOne(_intervalMs); continue; }

            _ui.Post(_ => Publish(snap), null);
            _wake.WaitOne(_intervalMs);
        }
    }

    // Runs on the UI thread, so the history buffers are only ever touched there.
    private void Publish(Snapshot s)
    {
        if (_stopping) return;
        Latest = s;
        CpuLoad.Add(s.CpuLoad);
        GpuLoad.Add(s.GpuLoad);
        RamLoad.Add(s.RamLoad);
        CpuTemp.Add(s.CpuTemp);
        GpuTemp.Add(s.GpuTemp);
        CpuTempRange.Add(s.CpuTemp);
        GpuTempRange.Add(s.GpuTemp);
        Updated?.Invoke(s);
    }

    public void Dispose()
    {
        _stopping = true;
        _wake.Set();
        _thread.Join(2000);
        _wake.Dispose();
    }
}
