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

public sealed class AppItem
{
    public string Name { get; set; } = "";
    public string Publisher { get; set; } = "";
    public string ExecutablePath { get; set; } = "";
    public AppSource Source { get; set; }
    public bool IsRunning { get; set; }
    public ImageSource? Icon { get; set; }

    public string Status { get; set; } = "مجاز";
    public string DownloadSpeed { get; set; } = "↓ 0 KB/s";
    public string UploadSpeed { get; set; } = "↑ 0 KB/s";
    public string UsageToday { get; set; } = "0 MB";
    public string Initial => string.IsNullOrWhiteSpace(Name) ? "?" : Name.Substring(0, 1).ToUpperInvariant();
    public string SourceLabel => Source switch
    {
        AppSource.Portable => "پرتابل",
        AppSource.Running => "در حال اجرا",
        AppSource.System => "سیستم",
        _ => Publisher,
    };
}
