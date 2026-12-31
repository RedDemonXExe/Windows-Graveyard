using System;
using System.Windows;
using System.Windows.Threading;

namespace StorageAI;

public partial class App : Application
{
    protected override void OnStartup(StartupEventArgs e)
    {
        DispatcherUnhandledException += App_DispatcherUnhandledException;
        AppDomain.CurrentDomain.UnhandledException += CurrentDomain_UnhandledException;

        try
        {
            base.OnStartup(e);
        }
        catch (Exception ex)
        {
            MessageBox.Show(ex.ToString(), "StorageAI Startup Error", MessageBoxButton.OK,
                MessageBoxImage.Error);
            Shutdown(-1);
        }
    }

    private static void App_DispatcherUnhandledException(object sender,
        DispatcherUnhandledExceptionEventArgs e)
    {
        MessageBox.Show(e.Exception.ToString(), "StorageAI Error", MessageBoxButton.OK,
            MessageBoxImage.Error);
        e.Handled = true;
    }

    private static void CurrentDomain_UnhandledException(object sender,
        UnhandledExceptionEventArgs e)
    {
        var exception = e.ExceptionObject as Exception;
        MessageBox.Show(exception?.ToString() ?? e.ExceptionObject?.ToString() ?? "Unknown error",
            "StorageAI Fatal Error", MessageBoxButton.OK, MessageBoxImage.Error);
    }
}
