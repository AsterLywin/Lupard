using System;
using System.IO;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

namespace Lupard.App;

public partial class App : Application
{
    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        var window = new MainWindow();
        int previewIndex = Array.IndexOf(e.Args, "--preview-render");
        if (previewIndex >= 0 && previewIndex + 1 < e.Args.Length)
        {
            string outputPath = e.Args[previewIndex + 1];
            window.Width = 1280;
            window.Height = 800;
            window.MinWidth = 1280;
            window.MinHeight = 800;
            window.WindowStartupLocation = WindowStartupLocation.CenterScreen;
            window.Show();

            var timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(14) };
            timer.Tick += (_, _) =>
            {
                timer.Stop();
                var bitmap = new RenderTargetBitmap(
                    (int)window.ActualWidth,
                    (int)window.ActualHeight,
                    96, 96, PixelFormats.Pbgra32);
                bitmap.Render(window);
                var encoder = new PngBitmapEncoder();
                encoder.Frames.Add(BitmapFrame.Create(bitmap));
                using (FileStream stream = File.Create(outputPath))
                {
                    encoder.Save(stream);
                }
                Shutdown();
            };
            timer.Start();
            return;
        }

        window.Show();
    }
}
