using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Effects;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Microsoft.Win32;

namespace StorageAI;

public partial class MainWindow : Window
{
    private const int SwHide = 0;
    private const int SwShow = 5;
    private const int MaxFolderIcons = 4;

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr FindWindow(string? lpClassName, string? lpWindowName);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    private readonly DispatcherTimer _statusTimer = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly List<DesktopFolder> _folders = [];
    private readonly HashSet<string> _appPaths = new(StringComparer.OrdinalIgnoreCase);
    private readonly HashSet<string> _filePaths = new(StringComparer.OrdinalIgnoreCase);
    private string _activeFolderName = "";

    public MainWindow()
    {
        InitializeComponent();
        _statusTimer.Tick += StatusTimer_Tick;
        _statusTimer.Start();
        AppDomain.CurrentDomain.ProcessExit += CurrentDomain_ProcessExit;

        Loaded += (_, _) =>
        {
            EnterOsMode();
            AddDefaultDesktopFolders();
            RefreshDesktopTiles();
            RefreshStatus();
        };
    }

    private void AddDefaultDesktopFolders()
    {
        var desktop = Environment.GetFolderPath(Environment.SpecialFolder.Desktop);
        var downloads = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        downloads = Path.Combine(downloads, "Downloads");

        AddFolder("Desktop", desktop);
        AddFolder("Downloads", downloads);

        var windowsApps = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows),
            "System32");
        var systemApps = new[] { "notepad.exe", "calc.exe", "mspaint.exe", "taskmgr.exe" }
            .Select(name => Path.Combine(windowsApps, name))
            .Where(File.Exists)
            .ToArray();
        if (systemApps.Length > 0)
        {
            var folder = new DesktopFolder("Windows Apps", windowsApps);
            foreach (var app in systemApps)
            {
                folder.Items.Add(new DesktopItem(Path.GetFileName(app), app, true));
            }

            _folders.Add(folder);
        }
    }

    private void AddFolder(string name, string path)
    {
        if (!Directory.Exists(path))
        {
            return;
        }

        var folder = new DesktopFolder(name, path);
        try
        {
            foreach (var file in Directory.EnumerateFiles(path)
                         .Where(IsLaunchable)
                         .Take(24))
            {
                folder.Items.Add(new DesktopItem(Path.GetFileName(file), file, IsExecutable(file)));
            }
        }
        catch (UnauthorizedAccessException)
        {
            // Directory discovery is best effort for protected desktop locations.
        }
        catch (IOException)
        {
            // Directory discovery is best effort while folders are being updated.
        }

        _folders.Add(folder);
    }

    private static bool IsLaunchable(string path)
    {
        var extension = Path.GetExtension(path).ToLowerInvariant();
        return extension is ".exe" or ".lnk" or ".url" or ".bat" or ".cmd" or ".pdf" or ".txt"
            or ".doc" or ".docx" or ".xls" or ".xlsx" or ".png" or ".jpg" or ".jpeg";
    }

    private static bool IsExecutable(string path)
    {
        return Path.GetExtension(path).Equals(".exe", StringComparison.OrdinalIgnoreCase);
    }

    private void RefreshDesktopTiles()
    {
        DesktopCanvas.Children.Clear();
        DesktopCanvas.Children.Add(DesktopLabel);

        var left = 34.0;
        var top = 142.0;
        var tileSize = 110.0;
        var gap = 28.0;

        foreach (var folder in _folders)
        {
            var tile = CreateFolderTile(folder);
            Canvas.SetLeft(tile, left);
            Canvas.SetTop(tile, top);
            DesktopCanvas.Children.Add(tile);

            left += tileSize + gap;
            if (left + tileSize > ActualWidth - 40)
            {
                left = 34;
                top += tileSize + gap + 32;
            }
        }

        var newFolder = CreateActionTile("+", "New Folder", AddNewFolder);
        Canvas.SetLeft(newFolder, left);
        Canvas.SetTop(newFolder, top);
        DesktopCanvas.Children.Add(newFolder);
    }

    private Border CreateFolderTile(DesktopFolder folder)
    {
        var tile = new Border
        {
            Width = 110,
            Height = 110,
            CornerRadius = new CornerRadius(24),
            Background = new SolidColorBrush(Color.FromArgb(0xD8, 0xF1, 0xF7, 0xFA)),
            BorderBrush = new SolidColorBrush(Color.FromArgb(0x88, 0xFF, 0xFF, 0xFF)),
            BorderThickness = new Thickness(1),
            Cursor = Cursors.Hand,
            Effect = new DropShadowEffect
            {
                BlurRadius = 22,
                Opacity = .26,
                ShadowDepth = 5,
                Color = Colors.Black
            }
        };

        var grid = new Grid();
        grid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(72) });
        grid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(38) });

        var iconGrid = new Grid
        {
            Margin = new Thickness(13, 11, 13, 2)
        };
        iconGrid.ColumnDefinitions.Add(new ColumnDefinition());
        iconGrid.ColumnDefinitions.Add(new ColumnDefinition());
        iconGrid.RowDefinitions.Add(new RowDefinition());
        iconGrid.RowDefinitions.Add(new RowDefinition());

        var iconItems = folder.Items.Take(MaxFolderIcons).ToList();
        while (iconItems.Count < MaxFolderIcons)
        {
            iconItems.Add(null!);
        }

        for (var index = 0; index < iconItems.Count; index++)
        {
            var item = iconItems[index];
            var image = item is null
                ? new Border { Background = Brushes.Transparent }
                : CreateIconImage(item.Path);
            image.Margin = new Thickness(3);
            Grid.SetColumn(image, index % 2);
            Grid.SetRow(image, index / 2);
            iconGrid.Children.Add(image);
        }

        grid.Children.Add(iconGrid);
        var name = new TextBlock
        {
            Text = folder.Name,
            Foreground = Brushes.White,
            FontSize = 12,
            FontWeight = FontWeights.SemiBold,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
            TextTrimming = TextTrimming.CharacterEllipsis
        };
        Grid.SetRow(name, 1);
        grid.Children.Add(name);
        tile.Child = grid;
        tile.MouseLeftButtonUp += (_, _) => OpenFolder(folder);
        return tile;
    }

    private Border CreateActionTile(string symbol, string label, Action handler)
    {
        var tile = new Border
        {
            Width = 110,
            Height = 110,
            CornerRadius = new CornerRadius(24),
            Background = new SolidColorBrush(Color.FromArgb(0xA8, 0x25, 0x39, 0x55)),
            BorderBrush = new SolidColorBrush(Color.FromArgb(0x88, 0xFF, 0xFF, 0xFF)),
            BorderThickness = new Thickness(1),
            Cursor = Cursors.Hand
        };
        var grid = new Grid();
        grid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(70) });
        grid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(40) });
        grid.Children.Add(new TextBlock
        {
            Text = symbol,
            FontSize = 30,
            Foreground = Brushes.White,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center
        });
        var labelText = new TextBlock
        {
            Text = label,
            Foreground = Brushes.White,
            FontSize = 12,
            FontWeight = FontWeights.SemiBold,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center
        };
        Grid.SetRow(labelText, 1);
        grid.Children.Add(labelText);
        tile.Child = grid;
        tile.MouseLeftButtonUp += (_, _) => handler();
        return tile;
    }

    private static FrameworkElement CreateIconImage(string path)
    {
        try
        {
            using var icon = System.Drawing.Icon.ExtractAssociatedIcon(path);
            if (icon is not null)
            {
                using var bitmap = icon.ToBitmap();
                using var stream = new MemoryStream();
                bitmap.Save(stream, System.Drawing.Imaging.ImageFormat.Png);
                stream.Position = 0;
                var source = new BitmapImage();
                source.BeginInit();
                source.CacheOption = BitmapCacheOption.OnLoad;
                source.StreamSource = stream;
                source.EndInit();
                source.Freeze();
                return new Image
                {
                    Source = source,
                    Stretch = Stretch.Uniform,
                    Width = 24,
                    Height = 24,
                    HorizontalAlignment = HorizontalAlignment.Center,
                    VerticalAlignment = VerticalAlignment.Center
                };
            }
        }
        catch
        {
            // A generic icon is shown when extraction fails.
        }

        return new Border
        {
            Width = 24,
            Height = 24,
            CornerRadius = new CornerRadius(6),
            Background = Brushes.DodgerBlue,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center
        };
    }

    private void OpenFolder(DesktopFolder folder)
    {
        _activeFolderName = folder.Name;
        FolderPopupTitle.Text = folder.Name;
        FolderPopupItems.Children.Clear();

        foreach (var item in folder.Items)
        {
            var card = new Button
            {
                Width = 112,
                Height = 112,
                Margin = new Thickness(8),
                Background = Brushes.Transparent,
                BorderThickness = new Thickness(0),
                Cursor = Cursors.Hand,
                Tag = item
            };
            card.Click += FolderItem_Click;
            var content = new StackPanel();
            content.Children.Add(CreateIconImage(item.Path));
            content.Children.Add(new TextBlock
            {
                Text = item.Name,
                Foreground = Brushes.White,
                TextAlignment = TextAlignment.Center,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 8, 0, 0),
                MaxHeight = 34
            });
            card.Content = content;
            FolderPopupItems.Children.Add(card);
        }

        if (folder.Items.Count == 0)
        {
            FolderPopupItems.Children.Add(new TextBlock
            {
                Text = "This folder is empty.",
                Foreground = Brushes.White,
                FontSize = 16,
                Margin = new Thickness(16)
            });
        }

        FolderOverlay.Visibility = Visibility.Visible;
        DesktopCanvas.Effect = new BlurEffect { Radius = 18 };
        FolderPopup.RenderTransform = new ScaleTransform(0.86, 0.86);
        FolderPopup.RenderTransformOrigin = new Point(.5, .5);
        var scaleX = new DoubleAnimation(0.86, 1, TimeSpan.FromMilliseconds(240))
        {
            EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut }
        };
        var scaleY = new DoubleAnimation(0.86, 1, TimeSpan.FromMilliseconds(240))
        {
            EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut }
        };
        ((ScaleTransform)FolderPopup.RenderTransform).BeginAnimation(ScaleTransform.ScaleXProperty, scaleX);
        ((ScaleTransform)FolderPopup.RenderTransform).BeginAnimation(ScaleTransform.ScaleYProperty, scaleY);
    }

    private void FolderItem_Click(object sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: DesktopItem item })
        {
            LaunchPath(item.Path);
        }
    }

    private void AddNewFolder()
    {
        var dialog = new OpenFolderDialog
        {
            Title = "Choose a folder for the desktop",
            Multiselect = false
        };
        if (dialog.ShowDialog() == true)
        {
            var name = Path.GetFileName(dialog.FolderName.TrimEnd(Path.DirectorySeparatorChar));
            AddFolder(name, dialog.FolderName);
            RefreshDesktopTiles();
        }
    }

    private void AddAppOrFile()
    {
        var dialog = new OpenFileDialog
        {
            Title = "Add an app or file",
            Multiselect = true
        };
        if (dialog.ShowDialog() != true)
        {
            return;
        }

        var folder = _folders.FirstOrDefault(f => f.Name == "Desktop") ?? new DesktopFolder("Desktop", "");
        foreach (var path in dialog.FileNames)
        {
            folder.Items.Add(new DesktopItem(Path.GetFileName(path), path, IsExecutable(path)));
            _filePaths.Add(path);
        }

        if (!_folders.Contains(folder))
        {
            _folders.Add(folder);
        }

        RefreshDesktopTiles();
    }

    private void AddAppOrFile_Click(object sender, RoutedEventArgs e) => AddAppOrFile();

    private void CloseFolderPopup_Click(object sender, RoutedEventArgs e)
    {
        FolderOverlay.Visibility = Visibility.Collapsed;
        DesktopCanvas.Effect = null;
    }

    private void FolderPopupHeader_Drag(object sender, MouseButtonEventArgs e)
    {
        if (e.LeftButton == MouseButtonState.Pressed)
        {
            DragMove();
        }
    }

    private void ExitToOriginal_Click(object sender, RoutedEventArgs e) => SwitchToOriginal();

    private void BootOs_Click(object sender, RoutedEventArgs e) => EnterOsMode();

    private void EnterOsMode()
    {
        HideTaskbar();
        OsShell.Visibility = Visibility.Visible;
        OriginalShell.Visibility = Visibility.Collapsed;
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        WindowState = WindowState.Maximized;
        Left = 0;
        Top = 0;
        Width = SystemParameters.PrimaryScreenWidth;
        Height = SystemParameters.PrimaryScreenHeight;
        _statusTimer.Start();
    }

    private void SwitchToOriginal()
    {
        RestoreTaskbar();
        FolderOverlay.Visibility = Visibility.Collapsed;
        DesktopCanvas.Effect = null;
        OsShell.Visibility = Visibility.Collapsed;
        OriginalShell.Visibility = Visibility.Visible;
        WindowState = WindowState.Normal;
        WindowStyle = WindowStyle.SingleBorderWindow;
        ResizeMode = ResizeMode.CanResize;
        Width = 1440;
        Height = 900;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        Left = (SystemParameters.PrimaryScreenWidth - Width) / 2;
        Top = (SystemParameters.PrimaryScreenHeight - Height) / 2;
    }

    private void HideTaskbar()
    {
        var handle = FindWindow("Shell_TrayWnd", null);
        if (handle != IntPtr.Zero && ShowWindow(handle, SwHide))
        {
        }
    }

    private void RestoreTaskbar()
    {
        var handle = FindWindow("Shell_TrayWnd", null);
        if (handle != IntPtr.Zero)
        {
            ShowWindow(handle, SwShow);
        }

    }

    private void StatusTimer_Tick(object? sender, EventArgs e) => RefreshStatus();

    private void RefreshStatus()
    {
        ClockText.Text = DateTime.Now.ToString("ddd, MMM d • h:mm tt");

        try
        {
            var drive = DriveInfo.GetDrives()
                .FirstOrDefault(d => d.Name.Equals("C:\\", StringComparison.OrdinalIgnoreCase) && d.IsReady);
            if (drive is not null)
            {
                var freeGb = drive.AvailableFreeSpace / 1024d / 1024 / 1024;
                DriveText.Text = $"C: {freeGb:F0} GB free";
            }
        }
        catch
        {
            DriveText.Text = "C: drive unavailable";
        }

        try
        {
            using var memory = new System.Diagnostics.PerformanceCounter(
                "Memory", "% Committed Bytes In Use");
            RamText.Text = $"RAM {memory.NextValue():F0}%";
        }
        catch
        {
            RamText.Text = "RAM --";
        }
    }

    private void OpenCleaner_Click(object sender, RoutedEventArgs e)
    {
        ShowOsWindow("StorageAI Auto-Sorter & Cleaner",
            "Preview and approve Downloads/Desktop sorting, or review files over 100 MB.",
            [
                ("Preview sort", PreviewSort),
                ("Find 100 MB+ files", FindLargeFiles),
                ("Run approved sort", RunSort)
            ]);
    }

    private void OpenOptimizer_Click(object sender, RoutedEventArgs e)
    {
        ShowOsWindow("PromptXD Optimizer & Smart CMD",
            "Run approved Windows optimizations or enter one Smart CMD command.",
            [
                ("Optimize network", () => RunAdminCommand("netsh int tcp set global autotuninglevel=normal")),
                ("Flush DNS", () => RunAdminCommand("ipconfig /flushdns")),
                ("Open Smart CMD", OpenSmartCmd)
            ]);
    }

    private void OpenInstaller_Click(object sender, RoutedEventArgs e)
    {
        ShowOsWindow("App Installer (Winget)",
            "Search and install applications using Microsoft WinGet.",
            [
                ("Open WinGet UI", () => LaunchPath("winget")),
                ("Search apps", () => RunAdminCommand("winget search"))
            ]);
    }

    private void OpenSettings_Click(object sender, RoutedEventArgs e)
    {
        ShowOsWindow("OS Theme & Wallpaper",
            "Choose the StoragexD-OS glass appearance.",
            [
                ("Light Glass", () => SetWallpaper(true)),
                ("Dark Glass", () => SetWallpaper(false))
            ]);
    }

    private void SetWallpaper(bool light)
    {
        WallpaperGlow.Color = light ? Color.FromRgb(0xD7, 0xE5, 0xF5) : Color.FromRgb(0x8B, 0x5C, 0xF6);
        WallpaperMid.Color = light ? Color.FromRgb(0x93, 0xC5, 0xFD) : Color.FromRgb(0x25, 0x63, 0xEB);
        WallpaperDark.Color = light ? Color.FromRgb(0xE8, 0xEE, 0xF5) : Color.FromRgb(0x09, 0x0D, 0x16);
    }

    private void AskStorageAi_Click(object sender, RoutedEventArgs e) => RunAskCommand();

    private void AskBox_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter)
        {
            RunAskCommand();
        }
    }

    private void RunAskCommand()
    {
        var command = AskBox.Text.Trim();
        if (string.IsNullOrEmpty(command))
        {
            AskBox.Text = "Try: clean downloads, find large files, or open settings";
            return;
        }

        if (command.Contains("large", StringComparison.OrdinalIgnoreCase))
        {
            FindLargeFiles();
        }
        else if (command.Contains("clean", StringComparison.OrdinalIgnoreCase))
        {
            PreviewSort();
        }
        else if (command.Contains("setting", StringComparison.OrdinalIgnoreCase))
        {
            OpenSettings_Click(this, new RoutedEventArgs());
        }
        else
        {
            MessageBox.Show($"StorageAI understood: \"{command}\".\n\nUse the dock apps for executable actions.",
                "Ask StorageAI", MessageBoxButton.OK, MessageBoxImage.Information);
        }
    }

    private void PreviewSort()
    {
        var preview = BuildSortPreview();
        if (preview.Count == 0)
        {
            MessageBox.Show("No pending files were found in Downloads or Desktop.",
                "Sort Preview", MessageBoxButton.OK, MessageBoxImage.Information);
            return;
        }

        var text = new StringBuilder("The following files would be moved:\n\n");
        foreach (var item in preview.Take(40))
        {
            text.AppendLine($"• {item.Source} → {item.Destination}");
        }

        var result = MessageBox.Show(text.ToString(), "Permission Preview",
            MessageBoxButton.YesNo, MessageBoxImage.Question);
        if (result == MessageBoxResult.Yes)
        {
            ExecuteSort(preview);
        }
    }

    private void RunSort() => PreviewSort();

    private List<SortMove> BuildSortPreview()
    {
        var moves = new List<SortMove>();
        foreach (var root in new[]
                 {
                     Environment.GetFolderPath(Environment.SpecialFolder.Desktop),
                     Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads")
                 })
        {
            if (!Directory.Exists(root))
            {
                continue;
            }

            foreach (var file in Directory.EnumerateFiles(root))
            {
                var extension = Path.GetExtension(file).ToLowerInvariant();
                var category = extension switch
                {
                    ".jpg" or ".jpeg" or ".png" or ".gif" or ".bmp" => "Pictures",
                    ".doc" or ".docx" or ".pdf" or ".txt" => "Documents",
                    ".zip" or ".rar" or ".7z" => "Archives",
                    ".exe" or ".msi" => "Installers",
                    ".mp3" or ".wav" or ".flac" => "Music",
                    ".mp4" or ".mkv" or ".avi" => "Videos",
                    _ => "Other"
                };
                var destination = Path.Combine(root, category, Path.GetFileName(file));
                moves.Add(new SortMove(file, destination));
            }
        }
        return moves;
    }

    private static void ExecuteSort(IEnumerable<SortMove> moves)
    {
        foreach (var move in moves)
        {
            try
            {
                Directory.CreateDirectory(Path.GetDirectoryName(move.Destination)!);
                if (!File.Exists(move.Destination))
                {
                    File.Move(move.Source, move.Destination);
                }
            }
            catch (Exception ex)
            {
                MessageBox.Show(ex.Message, "Sort error", MessageBoxButton.OK, MessageBoxImage.Warning);
            }
        }
    }

    private void FindLargeFiles()
    {
        var roots = new[]
        {
            Environment.GetFolderPath(Environment.SpecialFolder.Desktop),
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads")
        };
        var large = new List<(string Path, long Size)>();
        foreach (var root in roots)
        {
            if (!Directory.Exists(root))
            {
                continue;
            }

            try
            {
                foreach (var file in Directory.EnumerateFiles(root, "*", SearchOption.AllDirectories))
                {
                    try
                    {
                        var info = new FileInfo(file);
                        if (info.Length > 100 * 1024 * 1024)
                        {
                            large.Add((file, info.Length));
                        }
                    }
                    catch (UnauthorizedAccessException)
                    {
                    }
                }
            }
            catch (UnauthorizedAccessException)
            {
            }
        }

        var text = large.Count == 0
            ? "No files larger than 100 MB were found."
            : string.Join("\n", large.Take(50).Select(f => $"{f.Path} — {f.Size / 1024 / 1024:F0} MB"));
        MessageBox.Show(text, "Space Hogs", MessageBoxButton.OK, MessageBoxImage.Information);
    }

    private void OpenSmartCmd()
    {
        var command = Microsoft.VisualBasic.Interaction.InputBox(
            "Enter one Windows CMD command. StorageAI will ask for permission before running it.",
            "Smart CMD", "ipconfig");
        if (!string.IsNullOrWhiteSpace(command))
        {
            RunAdminCommand(command);
        }
    }

    private static void RunAdminCommand(string command)
    {
        var result = MessageBox.Show(
            $"Run this command in Windows CMD?\n\n{command}",
            "Permission required", MessageBoxButton.YesNo, MessageBoxImage.Warning);
        if (result != MessageBoxResult.Yes)
        {
            return;
        }

        try
        {
            Process.Start(new ProcessStartInfo
            {
                FileName = "cmd.exe",
                Arguments = $"/k {command}",
                UseShellExecute = true
            });
        }
        catch (Exception ex)
        {
            MessageBox.Show(ex.Message, "Command error", MessageBoxButton.OK, MessageBoxImage.Error);
        }
    }

    private void ShowOsWindow(string title, string description,
        (string Label, Action Action)[] actions)
    {
        var existing = OsShell.Children.OfType<Border>()
            .FirstOrDefault(b => b.Tag?.ToString() == title);
        if (existing is not null)
        {
            existing.Visibility = Visibility.Visible;
            Panel.SetZIndex(existing, 1000);
            return;
        }

        var panel = new Border
        {
            Tag = title,
            Width = 520,
            Height = 360,
            CornerRadius = new CornerRadius(24),
            Background = new SolidColorBrush(Color.FromArgb(0xF2, 0x1E, 0x29, 0x3B)),
            BorderBrush = new SolidColorBrush(Color.FromArgb(0x88, 0xFF, 0xFF, 0xFF)),
            BorderThickness = new Thickness(1),
            HorizontalAlignment = HorizontalAlignment.Left,
            VerticalAlignment = VerticalAlignment.Top,
            Margin = new Thickness(180, 130, 0, 0),
            Effect = new DropShadowEffect
            {
                BlurRadius = 36,
                ShadowDepth = 10,
                Opacity = .5,
                Color = Colors.Black
            }
        };
        var content = new Grid();
        content.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        content.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        content.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });

        var header = new Border
        {
            Height = 54,
            Padding = new Thickness(18, 10, 10, 10),
            Cursor = Cursors.SizeAll
        };
        header.MouseLeftButtonDown += (s, e) =>
        {
            if (e.LeftButton == MouseButtonState.Pressed)
            {
                DragFloatingWindow(panel, e);
            }
        };
        var titleText = new TextBlock
        {
            Text = title,
            Foreground = Brushes.White,
            FontSize = 17,
            FontWeight = FontWeights.SemiBold,
            VerticalAlignment = VerticalAlignment.Center
        };
        header.Child = titleText;
        Grid.SetRow(header, 0);
        content.Children.Add(header);

        var body = new TextBlock
        {
            Text = description,
            Foreground = new SolidColorBrush(Color.FromRgb(0xC4, 0xCF, 0xDD)),
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(18, 8, 18, 18)
        };
        Grid.SetRow(body, 1);
        content.Children.Add(body);

        var actionPanel = new StackPanel { Margin = new Thickness(18, 4, 18, 18) };
        foreach (var (label, action) in actions)
        {
            var button = new Button
            {
                Content = label,
                Style = (Style)FindResource("GlassButton"),
                Margin = new Thickness(0, 0, 0, 10),
                HorizontalAlignment = HorizontalAlignment.Stretch,
                Tag = action
            };
            button.Click += (_, _) => ((Action)button.Tag!)();
            actionPanel.Children.Add(button);
        }
        Grid.SetRow(actionPanel, 2);
        content.Children.Add(actionPanel);
        panel.Child = content;
        OsShell.Children.Add(panel);
    }

    private static void LaunchPath(string path)
    {
        try
        {
            Process.Start(new ProcessStartInfo
            {
                FileName = path,
                UseShellExecute = true
            });
        }
        catch (Exception ex)
        {
            MessageBox.Show(ex.Message, "Unable to open", MessageBoxButton.OK, MessageBoxImage.Error);
        }
    }

    private static void DragFloatingWindow(Border panel, MouseButtonEventArgs e)
    {
        var start = e.GetPosition(panel);
        var parent = (FrameworkElement)panel.Parent;
        var margin = panel.Margin;
        panel.CaptureMouse();

        MouseEventHandler move = (_, moveArgs) =>
        {
            var position = moveArgs.GetPosition(parent);
            panel.Margin = new Thickness(
                margin.Left + position.X - start.X,
                margin.Top + position.Y - start.Y,
                margin.Right,
                margin.Bottom);
        };
        MouseButtonEventHandler? up = null;
        up = (_, _) =>
        {
            panel.MouseMove -= move;
            panel.MouseLeftButtonUp -= up;
            panel.ReleaseMouseCapture();
        };

        panel.MouseMove += move;
        panel.MouseLeftButtonUp += up;
    }

    private void DockIcon_MouseEnter(object sender, MouseEventArgs e)
    {
        if (sender is Button button)
        {
            AnimateScale(button, 1.18);
        }
    }

    private void DockIcon_MouseLeave(object sender, MouseEventArgs e)
    {
        if (sender is Button button)
        {
            AnimateScale(button, 1);
        }
    }

    private static void AnimateScale(FrameworkElement element, double scale)
    {
        var transform = element.RenderTransform as ScaleTransform ?? new ScaleTransform(1, 1);
        element.RenderTransform = transform;
        transform.BeginAnimation(ScaleTransform.ScaleXProperty,
            new DoubleAnimation(scale, TimeSpan.FromMilliseconds(160)));
        transform.BeginAnimation(ScaleTransform.ScaleYProperty,
            new DoubleAnimation(scale, TimeSpan.FromMilliseconds(160)));
    }

    private void Window_Closed(object sender, EventArgs e)
    {
        RestoreTaskbar();
        _statusTimer.Stop();
    }

    private void CurrentDomain_ProcessExit(object? sender, EventArgs e)
    {
        RestoreTaskbar();
    }

    private sealed record DesktopItem(string Name, string Path, bool IsExecutable);

    private sealed class DesktopFolder(string name, string path)
    {
        public string Name { get; } = name;
        public string Path { get; } = path;
        public List<DesktopItem> Items { get; } = [];
    }

    private sealed record SortMove(string Source, string Destination);
}
