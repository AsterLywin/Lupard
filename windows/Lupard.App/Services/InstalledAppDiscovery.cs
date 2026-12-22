using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text.RegularExpressions;
using Lupard.App.Models;
using Microsoft.Win32;

namespace Lupard.App.Services;

/// <summary>
/// Builds the simple app list from several Windows sources. No single source
/// covers installed, Store, running, and portable programs, so results are
/// merged by normalized executable path.
/// </summary>
public sealed class InstalledAppDiscovery
{
    private static readonly string[] HiddenNameParts =
    {
        "uninstall", "unins", "setup", "installer", "update", "updater",
        "crashpad", "crashhandler", "helper", "service",
    };

    public IReadOnlyList<AppItem> Discover()
    {
        var byPath = new Dictionary<string, AppItem>(StringComparer.OrdinalIgnoreCase);

        foreach (AppItem app in FromUninstallRegistry())
        {
            Add(byPath, app);
        }

        foreach (AppItem app in FromStartMenu())
        {
            Add(byPath, app);
        }

        foreach (AppItem app in FromRunningProcesses())
        {
            if (byPath.TryGetValue(Normalize(app.ExecutablePath), out AppItem existing))
            {
                existing.IsRunning = true;
            }
            else
            {
                Add(byPath, app);
            }
        }

        return byPath.Values
            .OrderByDescending(app => app.IsRunning)
            .ThenBy(app => app.Name, StringComparer.CurrentCultureIgnoreCase)
            .ToList();
    }

    public AppItem FromPortablePath(string path)
    {
        string fullPath = Path.GetFullPath(path);
        FileVersionInfo info = FileVersionInfo.GetVersionInfo(fullPath);
        return new AppItem
        {
            Name = FirstNonEmpty(info.ProductName, info.FileDescription, Path.GetFileNameWithoutExtension(fullPath)),
            Publisher = info.CompanyName ?? "",
            ExecutablePath = fullPath,
            Source = AppSource.Portable,
            Icon = IconExtractor.FromExecutable(fullPath),
        };
    }

    public IReadOnlyList<string> FindPortableExecutables(string folder)
    {
        try
        {
            return Directory.EnumerateFiles(folder, "*.exe", SearchOption.TopDirectoryOnly)
                .Where(path => !IsHiddenHelper(path))
                .OrderByDescending(path => new FileInfo(path).Length)
                .Take(12)
                .ToList();
        }
        catch
        {
            return Array.Empty<string>();
        }
    }

    private static IEnumerable<AppItem> FromUninstallRegistry()
    {
        string[] roots =
        {
            @"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            @"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        };

        foreach (RegistryHive hive in new[] { RegistryHive.LocalMachine, RegistryHive.CurrentUser })
        {
            foreach (string rootPath in roots)
            {
                using RegistryKey? root = RegistryKey.OpenBaseKey(hive, RegistryView.Default)
                    .OpenSubKey(rootPath);
                if (root is null)
                {
                    continue;
                }

                foreach (string subKeyName in root.GetSubKeyNames())
                {
                    using RegistryKey? key = root.OpenSubKey(subKeyName);
                    if (key is null || IsSystemComponent(key))
                    {
                        continue;
                    }

                    string name = key.GetValue("DisplayName") as string ?? "";
                    string? exe = ResolveExecutable(
                        key.GetValue("DisplayIcon") as string,
                        key.GetValue("InstallLocation") as string,
                        name);
                    if (string.IsNullOrWhiteSpace(name) || exe is null || IsHiddenHelper(exe))
                    {
                        continue;
                    }

                    yield return new AppItem
                    {
                        Name = name.Trim(),
                        Publisher = key.GetValue("Publisher") as string ?? "",
                        ExecutablePath = exe,
                        Source = AppSource.Installed,
                        Icon = IconExtractor.FromExecutable(exe),
                    };
                }
            }
        }
    }

    private static IEnumerable<AppItem> FromStartMenu()
    {
        string[] folders =
        {
            Environment.GetFolderPath(Environment.SpecialFolder.CommonStartMenu),
            Environment.GetFolderPath(Environment.SpecialFolder.StartMenu),
        };

        foreach (string folder in folders.Where(Directory.Exists))
        {
            IEnumerable<string> shortcuts;
            try
            {
                shortcuts = Directory.EnumerateFiles(folder, "*.lnk", SearchOption.AllDirectories);
            }
            catch
            {
                continue;
            }

            foreach (string shortcut in shortcuts)
            {
                string? target = ShortcutTargetResolver.Resolve(shortcut);
                if (target is null || !File.Exists(target) || IsHiddenHelper(target))
                {
                    continue;
                }

                yield return new AppItem
                {
                    Name = Path.GetFileNameWithoutExtension(shortcut),
                    Publisher = PublisherOf(target),
                    ExecutablePath = target,
                    Source = AppSource.StartMenu,
                    Icon = IconExtractor.FromExecutable(target),
                };
            }
        }
    }

    private static IEnumerable<AppItem> FromRunningProcesses()
    {
        foreach (Process process in Process.GetProcesses())
        {
            string? path = null;
            try
            {
                path = process.MainModule?.FileName;
            }
            catch
            {
                // Elevated and protected processes may deny MainModule access.
            }

            if (string.IsNullOrWhiteSpace(path) || IsHiddenHelper(path!))
            {
                continue;
            }

            yield return new AppItem
            {
                Name = FirstNonEmpty(
                    FileVersionInfo.GetVersionInfo(path!).ProductName,
                    process.ProcessName),
                Publisher = PublisherOf(path!),
                ExecutablePath = path!,
                Source = IsWindowsPath(path!) ? AppSource.System : AppSource.Running,
                IsRunning = true,
                Icon = IconExtractor.FromExecutable(path!),
            };
        }
    }

    private static void Add(Dictionary<string, AppItem> byPath, AppItem app)
    {
        string key = Normalize(app.ExecutablePath);
        if (!byPath.ContainsKey(key))
        {
            byPath[key] = app;
        }
    }

    private static string Normalize(string path) => Path.GetFullPath(path).TrimEnd('\\');

    private static bool IsSystemComponent(RegistryKey key)
    {
        object? value = key.GetValue("SystemComponent");
        return value is int number && number == 1;
    }

    private static string? ResolveExecutable(string? displayIcon, string? installLocation, string name)
    {
        string? iconPath = ExtractExePath(displayIcon);
        if (iconPath is not null && File.Exists(iconPath))
        {
            return iconPath;
        }

        if (string.IsNullOrWhiteSpace(installLocation) || !Directory.Exists(installLocation))
        {
            return null;
        }

        try
        {
            return Directory.EnumerateFiles(installLocation!, "*.exe", SearchOption.TopDirectoryOnly)
                .Where(path => !IsHiddenHelper(path))
                .OrderByDescending(path => ScoreExecutable(path, name))
                .FirstOrDefault();
        }
        catch
        {
            return null;
        }
    }

    private static int ScoreExecutable(string path, string appName)
    {
        string file = Path.GetFileNameWithoutExtension(path);
        int score = 0;
        if (appName.IndexOf(file, StringComparison.OrdinalIgnoreCase) >= 0)
        {
            score += 10;
        }
        try
        {
            score += (int)Math.Min(5, new FileInfo(path).Length / (10 * 1024 * 1024));
        }
        catch
        {
        }
        return score;
    }

    private static string? ExtractExePath(string? value)
    {
        if (string.IsNullOrWhiteSpace(value))
        {
            return null;
        }

        Match match = Regex.Match(value!, @"^(?<path>.+?\.exe)(?:,\d+)?$", RegexOptions.IgnoreCase);
        return match.Success ? Environment.ExpandEnvironmentVariables(match.Groups["path"].Value.Trim('"')) : null;
    }

    private static bool IsHiddenHelper(string path)
    {
        string file = Path.GetFileNameWithoutExtension(path).ToLowerInvariant();
        return HiddenNameParts.Any(part => file.Contains(part));
    }

    private static bool IsWindowsPath(string path)
    {
        string windows = Environment.GetFolderPath(Environment.SpecialFolder.Windows);
        return path.StartsWith(windows, StringComparison.OrdinalIgnoreCase);
    }

    private static string PublisherOf(string path)
    {
        try
        {
            return FileVersionInfo.GetVersionInfo(path).CompanyName ?? "";
        }
        catch
        {
            return "";
        }
    }

    private static string FirstNonEmpty(params string?[] values) =>
        values.FirstOrDefault(value => !string.IsNullOrWhiteSpace(value))?.Trim() ?? "";
}
