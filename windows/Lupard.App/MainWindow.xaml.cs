using System.Collections.Generic;
using System.Windows;
using Lupard.App.Models;

namespace Lupard.App;

public partial class MainWindow : Window
{
    public MainWindow()
    {
        InitializeComponent();

        // Sample rows only. Installed-app discovery replaces this list in the
        // next phase; no sample app is treated as a real rule.
        AppsList.ItemsSource = new List<AppItem>
        {
            new()
            {
                Name = "Bedrock Nexus",
                Publisher = "Portable",
                Status = "مجاز",
                DownloadSpeed = "↓ 0 KB/s",
                UploadSpeed = "↑ 0 KB/s",
                UsageToday = "0 MB",
                Initial = "B",
            },
            new()
            {
                Name = "Browser",
                Publisher = "Installed",
                Status = "محدود",
                DownloadSpeed = "↓ 0 KB/s",
                UploadSpeed = "↑ 0 KB/s",
                UsageToday = "0 MB",
                Initial = "B",
            },
        };
    }
}
