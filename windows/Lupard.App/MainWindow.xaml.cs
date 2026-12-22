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
    private readonly InstalledAppDiscovery _discovery = new();
    private readonly ObservableCollection<AppItem> _visibleApps = new();
    private List<AppItem> _allApps = new();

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
        ApplyFilter();
    }

    private void ApplyFilter()
    {
        string query = SearchBox.Text.Trim();
        IEnumerable<AppItem> filtered = _allApps;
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
    }

    private void OnSearchChanged(object sender, TextChangedEventArgs e) => ApplyFilter();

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

        ApplyFilter();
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
