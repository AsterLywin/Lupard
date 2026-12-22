using System;
using System.IO.Pipes;
using System.Text;
using System.Threading.Tasks;
using Lupard.App.Models;

namespace Lupard.App.Services;

public sealed class ServiceClient
{
    public async Task<bool> SetAccessAsync(AppItem app)
    {
        string access = app.Access switch
        {
            AppAccess.Block => "block",
            AppAccess.Ask => "ask",
            _ => "allow",
        };
        string path = app.ExecutablePath.Replace("\\", "\\\\").Replace("\"", "\\\"");
        string Num(ulong? v) => v.HasValue ? v.Value.ToString() : "null";
        string json = "{\"command\":\"set_rule\",\"rule\":{\"executable_path\":\"" + path +
                      "\",\"access\":\"" + access +
                      "\",\"download_limit_bps\":" + Num(app.DownloadLimitBps) +
                      ",\"upload_limit_bps\":" + Num(app.UploadLimitBps) +
                      ",\"quota_bytes\":" + Num(app.QuotaBytes) +
                      ",\"schedule_start\":" + (app.ScheduleStart?.ToString() ?? "null") +
                      ",\"schedule_end\":" + (app.ScheduleEnd?.ToString() ?? "null") +
                      ",\"schedule_days\":0}}";
        return await SendAsync(json);
    }

    public async Task<string> GetVpnModeAsync()
    {
        try
        {
            using var pipe = new NamedPipeClientStream(".", "LupardService", PipeDirection.InOut);
            await pipe.ConnectAsync(800);
            byte[] payload = Encoding.UTF8.GetBytes("{\"command\":\"vpn_status\"}");
            await pipe.WriteAsync(payload, 0, payload.Length);
            byte[] buffer = new byte[65536];
            int read = await pipe.ReadAsync(buffer, 0, buffer.Length);
            string response = Encoding.UTF8.GetString(buffer, 0, read);
            if (response.Contains("\"mode\":\"tun\"")) return "tun";
            if (response.Contains("\"mode\":\"proxy\"")) return "proxy";
            if (response.Contains("\"mode\":\"mesh\"")) return "mesh";
            return "none";
        }
        catch { return "none"; }
    }

    public async Task<System.Collections.Generic.List<string>> GetPendingAskAsync()
    {
        var result = new System.Collections.Generic.List<string>();
        try
        {
            using var pipe = new NamedPipeClientStream(".", "LupardService", PipeDirection.InOut);
            await pipe.ConnectAsync(800);
            byte[] payload = Encoding.UTF8.GetBytes("{\"command\":\"pending_ask\"}");
            await pipe.WriteAsync(payload, 0, payload.Length);
            byte[] buffer = new byte[65536];
            int read = await pipe.ReadAsync(buffer, 0, buffer.Length);
            string response = Encoding.UTF8.GetString(buffer, 0, read);
            foreach (System.Text.RegularExpressions.Match m in
                System.Text.RegularExpressions.Regex.Matches(response, "\"([A-Za-z]:\\\\[^\"]+)\""))
                result.Add(m.Groups[1].Value.Replace("\\\\", "\\"));
        }
        catch { }
        return result;
    }

    public Task<bool> SetProfileAsync(string name) =>
        SendAsync("{\"command\":\"set_profile\",\"name\":\"" + name + "\"}");

    public async Task<(ulong totalBytes, string topApp)> GetDashboardAsync()
    {
        try
        {
            using var pipe = new NamedPipeClientStream(".", "LupardService", PipeDirection.InOut);
            await pipe.ConnectAsync(800);
            byte[] payload = Encoding.UTF8.GetBytes("{\"command\":\"stats\"}");
            await pipe.WriteAsync(payload, 0, payload.Length);
            byte[] buffer = new byte[262144];
            int read = await pipe.ReadAsync(buffer, 0, buffer.Length);
            string response = Encoding.UTF8.GetString(buffer, 0, read);
            ulong total = 0; ulong best = 0; string top = "";
            foreach (System.Text.RegularExpressions.Match m in System.Text.RegularExpressions.Regex.Matches(
                response, "\u0022executable_path\u0022:\u0022([^\u0022]+)\u0022[^}]*\u0022usage_today_bytes\u0022:(\\d+)"))
            {
                ulong usage = ulong.Parse(m.Groups[2].Value);
                total += usage;
                if (usage > best) { best = usage; top = m.Groups[1].Value; }
            }
            return (total, top);
        }
        catch { return (0, ""); }
    }

    public Task<bool> EmergencyStopAsync() =>
        SendAsync("{\"command\":\"emergency_stop\"}");

    public Task<bool> PingAsync() => SendAsync("{\"command\":\"ping\"}");

    private static async Task<bool> SendAsync(string json)
    {
        try
        {
            using var pipe = new NamedPipeClientStream(".", "LupardService", PipeDirection.InOut);
            await pipe.ConnectAsync(800);
            byte[] payload = Encoding.UTF8.GetBytes(json);
            await pipe.WriteAsync(payload, 0, payload.Length);
            byte[] buffer = new byte[65536];
            int read = await pipe.ReadAsync(buffer, 0, buffer.Length);
            string response = Encoding.UTF8.GetString(buffer, 0, read);
            return response.Contains("\"result\":\"ok\"") || response.Contains("\"result\":\"pong\"");
        }
        catch
        {
            return false;
        }
    }
}
