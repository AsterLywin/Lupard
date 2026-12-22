using System.ComponentModel;
using System.Runtime.CompilerServices;
using System.Windows.Media;

namespace Lupard.App.Models;

public enum AppSource
{
    Installed,
    StartMenu,
    Running,
    Portable,
    System,
}

public enum AppAccess
{
    Allow,
    Block,
    Ask,
}

public sealed class AppItem : INotifyPropertyChanged
{
    private AppAccess _access = AppAccess.Allow;
    private bool _isRunning;

    public string Name { get; set; } = "";
    public string Publisher { get; set; } = "";
    public string ExecutablePath { get; set; } = "";
    public AppSource Source { get; set; }
    public ImageSource? Icon { get; set; }

    public bool IsRunning
    {
        get => _isRunning;
        set { _isRunning = value; OnPropertyChanged(); OnPropertyChanged(nameof(RunningLabel)); }
    }

    public AppAccess Access
    {
        get => _access;
        set { _access = value; OnPropertyChanged(); OnPropertyChanged(nameof(Status)); }
    }

    public string DownloadLimit { get; set; } = "بدون محدودیت";
    public string UploadLimit { get; set; } = "بدون محدودیت";
    public string Quota { get; set; } = "بدون محدودیت";
    public ulong? DownloadLimitBps { get; set; }
    public ulong? UploadLimitBps { get; set; }
    public ulong? QuotaBytes { get; set; }
    public int? ScheduleStart { get; set; }
    public int? ScheduleEnd { get; set; }
    public string DownloadSpeed { get; set; } = "↓ 0 KB/s";
    public string UploadSpeed { get; set; } = "↑ 0 KB/s";
    public string UsageToday { get; set; } = "0 MB";
    public string Initial => string.IsNullOrWhiteSpace(Name) ? "?" : Name.Substring(0, 1).ToUpperInvariant();
    public string RunningLabel => IsRunning ? "● در حال اجرا" : "○ بسته";
    public string Status => Access switch
    {
        AppAccess.Block => "مسدود",
        AppAccess.Ask => "پرسش",
        _ => "مجاز",
    };
    public string SourceLabel => Source switch
    {
        AppSource.Portable => "پرتابل",
        AppSource.Running => "در حال اجرا",
        AppSource.System => "سیستم",
        _ => Publisher,
    };

    public event PropertyChangedEventHandler? PropertyChanged;

    private void OnPropertyChanged([CallerMemberName] string? name = null) =>
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
}
