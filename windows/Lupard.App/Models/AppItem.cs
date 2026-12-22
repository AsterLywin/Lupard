namespace Lupard.App.Models;

public sealed class AppItem
{
    public required string Name { get; init; }
    public required string Publisher { get; init; }
    public required string Status { get; init; }
    public required string DownloadSpeed { get; init; }
    public required string UploadSpeed { get; init; }
    public required string UsageToday { get; init; }
    public required string Initial { get; init; }
}
