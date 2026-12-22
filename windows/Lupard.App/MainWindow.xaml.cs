using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using Lupard.App.Models;
using Lupard.App.Services;
using Microsoft.Win32;

namespace Lupard.App;

public partial class MainWindow : Window
{
    private enum AppFilter { All, Running, Portable, System }

    private readonly InstalledAppDiscovery _discovery = new();
    private readonly ServiceClient _service = new();
    private readonly ObservableCollection<AppItem> _visibleApps = new();
    private List<AppItem> _allApps = new();
    private AppFilter _filter = AppFilter.All;
    private AppItem? _selectedApp;
    private ResourceDictionary? _themeColors;

    public MainWindow()
    {
        InitializeComponent();
        AppsList.ItemsSource = _visibleApps;
        Loaded += async (_, _) => await LoadAppsAsync();
    }

    private async Task LoadAppsAsync()
    {
        IReadOnlyList<AppItem> apps = await Task.Run(() => _discovery.Discover());
        _allApps = apps.ToList();
        ActiveCountText.Text = _allApps.Count(app => app.IsRunning).ToString();
        SubtitleText.Text = $"{_allApps.Count} برنامه · Windows";
        ApplyFilter();
    }

    private void ApplyFilter()
    {
        string query = SearchBox.Text.Trim();
        IEnumerable<AppItem> filtered = _filter switch
        {
            AppFilter.Running => _allApps.Where(app => app.IsRunning),
            AppFilter.Portable => _allApps.Where(app => app.Source == AppSource.Portable),
            AppFilter.System => _allApps.Where(app => app.Source == AppSource.System),
            _ => _allApps.Where(app => app.Source != AppSource.System),
        };

        if (query.Length > 0)
        {
            filtered = filtered.Where(app =>
                app.Name.IndexOf(query, StringComparison.CurrentCultureIgnoreCase) >= 0 ||
                app.Publisher.IndexOf(query, StringComparison.CurrentCultureIgnoreCase) >= 0 ||
                app.ExecutablePath.IndexOf(query, StringComparison.OrdinalIgnoreCase) >= 0);
        }

        _visibleApps.Clear();
        foreach (AppItem app in filtered)
        {
            _visibleApps.Add(app);
        }

        EmptyText.Visibility = _visibleApps.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        if (_allApps.Count > 0 && _visibleApps.Count == 0)
        {
            EmptyText.Text = "برنامه‌ای پیدا نشد";
        }
    }

    private void SetFilter(AppFilter filter)
    {
        _filter = filter;
        FilterAll.Tag = filter == AppFilter.All ? "Selected" : null;
        FilterRunning.Tag = filter == AppFilter.Running ? "Selected" : null;
        FilterPortable.Tag = filter == AppFilter.Portable ? "Selected" : null;
        FilterSystem.Tag = filter == AppFilter.System ? "Selected" : null;
        ApplyFilter();
    }

    private void OnFilterAll(object sender, RoutedEventArgs e) => SetFilter(AppFilter.All);
    private void OnFilterRunning(object sender, RoutedEventArgs e) => SetFilter(AppFilter.Running);
    private void OnFilterPortable(object sender, RoutedEventArgs e) => SetFilter(AppFilter.Portable);
    private void OnFilterSystem(object sender, RoutedEventArgs e) => SetFilter(AppFilter.System);
    private void OnSearchChanged(object sender, TextChangedEventArgs e) => ApplyFilter();

    private void OnAppSelected(object sender, SelectionChangedEventArgs e)
    {
        _selectedApp = AppsList.SelectedItem as AppItem;
        if (_selectedApp is null)
        {
            return;
        }

        DetailTitle.Text = _selectedApp.Name;
        DetailPath.Text = _selectedApp.ExecutablePath;
        DownloadLimitText.Text = _selectedApp.DownloadLimit;
        UploadLimitText.Text = _selectedApp.UploadLimit;
        QuotaText.Text = _selectedApp.Quota;
        RefreshAccessButtons();
    }

    private void SetAccess(AppAccess access)
    {
        if (_selectedApp is null)
        {
            return;
        }

        _selectedApp.Access = access;
        RefreshAccessButtons();
        _ = _service.SetAccessAsync(_selectedApp);
    }

    private void RefreshAccessButtons()
    {
        AccessAllow.Tag = _selectedApp?.Access == AppAccess.Allow ? "Selected" : null;
        AccessAsk.Tag = _selectedApp?.Access == AppAccess.Ask ? "Selected" : null;
        AccessBlock.Tag = _selectedApp?.Access == AppAccess.Block ? "Selected" : null;
    }

    private void OnApplyLimits(object sender, RoutedEventArgs e)
    {
        if (_selectedApp == null) return;
        ulong? Mbps(string text) =>
            double.TryParse(text, System.Globalization.NumberStyles.Any,
                System.Globalization.CultureInfo.InvariantCulture, out double v) && v > 0
                ? (ulong)(v * 1_000_000) : null;
        _selectedApp.DownloadLimitBps = Mbps(DownloadLimitBox.Text);
        _selectedApp.UploadLimitBps = Mbps(UploadLimitBox.Text);
        _selectedApp.QuotaBytes =
            double.TryParse(QuotaBox.Text, System.Globalization.NumberStyles.Any,
                System.Globalization.CultureInfo.InvariantCulture, out double mb) && mb > 0
                ? (ulong)(mb * 1024 * 1024) : null;
        _ = _service.SetAccessAsync(_selectedApp);
    }

    private async void RefreshVpn()
    {
        string mode = await _service.GetVpnModeAsync();
        // System proxy is per-user, so the UI checks it directly.
        if (mode == "none")
        {
            try
            {
                using var key = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(
                    @"Software\Microsoft\Windows\CurrentVersion\Internet Settings");
                if (key?.GetValue("ProxyEnable") is int enabled && enabled != 0)
                    mode = "proxy";
            }
            catch { }
        }
        VpnStatusText.Text = mode switch
        {
            "tun" or "mesh" => (string)FindResource("VpnActive"),
            "proxy" => (string)FindResource("VpnProxy"),
            _ => (string)FindResource("VpnInactive"),
        };
    }

    private readonly System.Collections.Generic.HashSet<string> _promptedAsk = new();

    private async void CheckPendingAsk()
    {
        foreach (string path in await _service.GetPendingAskAsync())
        {
            if (!_promptedAsk.Add(path)) continue;
            var answer = MessageBox.Show(
                string.Format((string)FindResource("AskPrompt"), path),
                "Lupard", MessageBoxButton.YesNo, MessageBoxImage.Question);
            var app = new AppItem
            {
                ExecutablePath = path,
                Access = answer == MessageBoxResult.Yes ? AppAccess.Allow : AppAccess.Block,
            };
            await _service.SetAccessAsync(app);
        }
    }

    private async void RefreshDashboard()
    {
        var (total, top) = await _service.GetDashboardAsync();
        TodayUsageText.Text = total >= 1024UL * 1024 * 1024
            ? $"{total / 1024.0 / 1024 / 1024:0.##} GB"
            : $"{total / 1024.0 / 1024:0.#} MB";
        if (!string.IsNullOrEmpty(top))
            SubtitleText.Text = System.IO.Path.GetFileName(top.Replace("\\\\", "\\"));
    }

    private void SetProfile(string name, Button selected)
    {
        foreach (var b in new[] { ProfileNormalBtn, ProfileGamingBtn, ProfileDownloadBtn, ProfileFocusBtn })
            b.Tag = b == selected ? "Selected" : null;
        _ = _service.SetProfileAsync(name);
    }
    private void OnProfileNormal(object sender, RoutedEventArgs e) => SetProfile("normal", ProfileNormalBtn);
    private void OnProfileGaming(object sender, RoutedEventArgs e) => SetProfile("gaming", ProfileGamingBtn);
    private void OnProfileDownload(object sender, RoutedEventArgs e) => SetProfile("download", ProfileDownloadBtn);
    private void OnProfileFocus(object sender, RoutedEventArgs e) => SetProfile("focus", ProfileFocusBtn);

    private System.Windows.Forms.NotifyIcon? _tray;

    private void SetupTray()
    {
        _tray = new System.Windows.Forms.NotifyIcon
        {
            Text = "Lupard",
            Visible = true,
            Icon = System.Drawing.Icon.ExtractAssociatedIcon(
                System.Reflection.Assembly.GetExecutingAssembly().Location),
        };
        var menu = new System.Windows.Forms.ContextMenuStrip();
        menu.Items.Add("Lupard", null, (_, _) => { Show(); WindowState = WindowState.Normal; Activate(); });
        menu.Items.Add((string)FindResource("EmergencyStop"), null, async (_, _) => await _service.EmergencyStopAsync());
        menu.Items.Add("Exit", null, (_, _) => { _tray.Visible = false; Close(); });
        _tray.ContextMenuStrip = menu;
        _tray.DoubleClick += (_, _) => { Show(); WindowState = WindowState.Normal; Activate(); };
        StateChanged += (_, _) => { if (WindowState == WindowState.Minimized) Hide(); };
    }

    private void LoadAutoStart()
    {
        using var key = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(
            @"Software\Microsoft\Windows\CurrentVersion\Run");
        AutoStartBox.IsChecked = key?.GetValue("Lupard") != null;
    }

    private void OnAutoStart(object sender, RoutedEventArgs e)
    {
        using var key = Microsoft.Win32.Registry.CurrentUser.CreateSubKey(
            @"Software\Microsoft\Windows\CurrentVersion\Run");
        if (AutoStartBox.IsChecked == true)
            key.SetValue("Lupard", "\"" + System.Reflection.Assembly.GetExecutingAssembly().Location + "\"");
        else
            key.DeleteValue("Lupard", false);
    }

    private async void OnEmergencyStop(object sender, RoutedEventArgs e) =>
        await _service.EmergencyStopAsync();

    private void OnAccessAllow(object sender, RoutedEventArgs e) => SetAccess(AppAccess.Allow);
    private void OnAccessAsk(object sender, RoutedEventArgs e) => SetAccess(AppAccess.Ask);
    private void OnAccessBlock(object sender, RoutedEventArgs e) => SetAccess(AppAccess.Block);

    private void ApplyTheme(string fileName, Button selected)
    {
        var dictionary = new ResourceDictionary
        {
            Source = new Uri($"Themes/{fileName}", UriKind.Relative),
        };

        // Keep the base styles and overlay only the palette colors.
        if (_themeColors is not null)
        {
            Application.Current.Resources.MergedDictionaries.Remove(_themeColors);
        }
        _themeColors = dictionary;
        Application.Current.Resources.MergedDictionaries.Add(dictionary);
        ThemeCinema.Tag = selected == ThemeCinema ? "Selected" : null;
        ThemeArcade.Tag = selected == ThemeArcade ? "Selected" : null;
        ThemeNavy.Tag = selected == ThemeNavy ? "Selected" : null;
    }

    private void OnThemeCinema(object sender, RoutedEventArgs e) => ApplyTheme("Cinema.xaml", ThemeCinema);
    private void OnThemeArcade(object sender, RoutedEventArgs e) => ApplyTheme("Arcade.xaml", ThemeArcade);
    private void OnThemeNavy(object sender, RoutedEventArgs e) => ApplyTheme("NavyRed.xaml", ThemeNavy);

    private void OnAddPortable(object sender, RoutedEventArgs e)
    {
        var dialog = new OpenFileDialog
        {
            Title = "افزودن برنامه پرتابل",
            Filter = "برنامه (*.exe)|*.exe|میانبر (*.lnk)|*.lnk",
            Multiselect = true,
        };
        if (dialog.ShowDialog(this) == true)
        {
            AddPortablePaths(dialog.FileNames);
        }
    }

    private void OnDragOver(object sender, DragEventArgs e)
    {
        e.Effects = e.Data.GetDataPresent(DataFormats.FileDrop)
            ? DragDropEffects.Copy
            : DragDropEffects.None;
        e.Handled = true;
    }

    private void OnDrop(object sender, DragEventArgs e)
    {
        if (e.Data.GetData(DataFormats.FileDrop) is string[] paths)
        {
            AddPortablePaths(paths);
        }
    }

    private void AddPortablePaths(IEnumerable<string> paths)
    {
        foreach (string path in paths)
        {
            if (Directory.Exists(path))
            {
                foreach (string exe in _discovery.FindPortableExecutables(path).Take(1))
                {
                    AddPortable(exe);
                }
            }
            else if (path.EndsWith(".lnk", StringComparison.OrdinalIgnoreCase))
            {
                string? target = ShortcutTargetResolver.Resolve(path);
                if (target is not null)
                {
                    AddPortable(target);
                }
            }
            else if (path.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) && File.Exists(path))
            {
                AddPortable(path);
            }
        }

        SetFilter(AppFilter.Portable);
    }

    private void AddPortable(string exePath)
    {
        AppItem app = _discovery.FromPortablePath(exePath);
        AppItem? existing = _allApps.FirstOrDefault(item =>
            string.Equals(item.ExecutablePath, app.ExecutablePath, StringComparison.OrdinalIgnoreCase));
        if (existing is null)
        {
            _allApps.Insert(0, app);
        }
        else
        {
            existing.Source = AppSource.Portable;
        }
    }
}
