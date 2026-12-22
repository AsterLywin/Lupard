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
            window.Width = 1000;
            window.Height = 700;
            window.MinWidth = 1000;
            window.MinHeight = 700;
            window.WindowStartupLocation = WindowStartupLocation.CenterScreen;
        }
        window.Show();
    }
}
