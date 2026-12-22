using System;
using System.Windows;

namespace Lupard.App;

public partial class App : Application
{
    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        var window = new MainWindow();
        if (Array.IndexOf(e.Args, "--preview") >= 0)
        {
            window.Width = 1280;
            window.Height = 800;
            window.MinWidth = 1280;
            window.MinHeight = 800;
            window.WindowStartupLocation = WindowStartupLocation.CenterScreen;
        }
        window.Show();
    }
}
