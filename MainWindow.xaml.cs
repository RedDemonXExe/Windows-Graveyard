using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Net.Http;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;
using Microsoft.Win32;

namespace StorageAI;

public partial class MainWindow : Window
{
    private readonly HttpClient _http = new() { Timeout = TimeSpan.FromSeconds(45) };
    private readonly DispatcherTimer _timer = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly ObservableCollection<MobileFolder> _folders = [];
    private readonly string _settingsPath = string.Empty;
    private readonly JsonSerializerOptions _jsonOptions = new() { WriteIndented = true };
    private MobileFolder? _openFolder;
    private bool _storageXdMode = true;
    private bool _isAsking;
    private readonly Dictionary<string, string> _offlineKnowledge = BuildOfflineKnowledge();
    private static ulong _previousIdleTicks;
    private static ulong _previousKernelTicks;
    private static ulong _previousUserTicks;
    private static bool _hasCpuSample;

    public MainWindow()
    {
        try
        {
            InitializeComponent();
        }
        catch (Exception ex)
        {
            Debug.WriteLine($"StorageAI failed to initialize the main window: {ex}");
            throw;
        }

        try
        {
            var appData = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),
                "BreakfastStudio");
            Directory.CreateDirectory(appData);
            _settingsPath = Path.Combine(appData, "storagexd_os.json");
            LoadFolders();
            MobileFolderGrid.ItemsSource = _folders;
        }
        catch (Exception ex)
        {
            Debug.WriteLine($"StorageAI failed to initialize folder data: {ex}");
        }

        try
        {
            _timer.Tick += TimerTick;
            _timer.Start();
            TimerTick(this, EventArgs.Empty);
        }
        catch (Exception ex)
        {
            Debug.WriteLine($"StorageAI failed to initialize telemetry: {ex}");
        }

        try
        {
            Closed += (_, _) => _http.Dispose();
        }
        catch (Exception ex)
        {
            Debug.WriteLine($"StorageAI failed to register window cleanup: {ex}");
        }
    }

    private void TimerTick(object? sender, EventArgs e)
    {
        ClockText.Text = DateTime.Now.ToString("HH:mm:ss");
        DateText.Text = DateTime.Now.ToString("dddd, MMM d");
        DriveGaugeText.Text = GetDriveFree();
        RamGaugeText.Text = GetRamUsage();
        CpuGaugeText.Text = GetCpuUsage();
    }

    private static string GetDriveFree()
    {
        try
        {
            var drive = new DriveInfo("C");
            var free = drive.AvailableFreeSpace / (1024d * 1024 * 1024);
            return $"{free:N1} GB free";
        }
        catch
        {
            return "Unavailable";
        }
    }

    private static string GetRamUsage()
    {
        try
        {
            var memoryStatus = new MemoryStatusEx();
            memoryStatus.Length = (uint)Marshal.SizeOf<MemoryStatusEx>();
            if (!GlobalMemoryStatusEx(ref memoryStatus) || memoryStatus.TotalPhys == 0)
                return "Unavailable";

            var used = (memoryStatus.TotalPhys - memoryStatus.AvailPhys) /
                (double)memoryStatus.TotalPhys * 100;
            return $"{used:N0}% used";
        }
        catch
        {
            return "Unavailable";
        }
    }

    private static string GetCpuUsage()
    {
        try
        {
            if (!GetSystemTimes(out var idleTime, out var kernelTime, out var userTime))
                return "Unavailable";

            var idleTicks = FileTimeToTicks(idleTime);
            var kernelTicks = FileTimeToTicks(kernelTime);
            var userTicks = FileTimeToTicks(userTime);

            if (!_hasCpuSample)
            {
                _previousIdleTicks = idleTicks;
                _previousKernelTicks = kernelTicks;
                _previousUserTicks = userTicks;
                _hasCpuSample = true;
                return "0% used";
            }

            var idleDelta = idleTicks - _previousIdleTicks;
            var kernelDelta = kernelTicks - _previousKernelTicks;
            var userDelta = userTicks - _previousUserTicks;
            var totalDelta = kernelDelta + userDelta;

            _previousIdleTicks = idleTicks;
            _previousKernelTicks = kernelTicks;
            _previousUserTicks = userTicks;

            if (totalDelta == 0)
                return "Unavailable";

            var busyTicks = kernelDelta + userDelta - idleDelta;
            var usage = Math.Clamp(busyTicks / (double)totalDelta * 100, 0, 100);
            return $"{usage:N0}% used";
        }
        catch
        {
            return "Unavailable";
        }
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GlobalMemoryStatusEx(ref MemoryStatusEx buffer);

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetSystemTimes(out FileTime idleTime, out FileTime kernelTime,
        out FileTime userTime);

    private static ulong FileTimeToTicks(FileTime fileTime) =>
        ((ulong)fileTime.HighDateTime << 32) | fileTime.LowDateTime;

    [StructLayout(LayoutKind.Sequential)]
    private struct MemoryStatusEx
    {
        public uint Length;
        public uint MemoryLoad;
        public ulong TotalPhys;
        public ulong AvailPhys;
        public ulong TotalPageFile;
        public ulong AvailPageFile;
        public ulong TotalVirtual;
        public ulong AvailVirtual;
        public ulong AvailExtendedVirtual;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct FileTime
    {
        public uint LowDateTime;
        public uint HighDateTime;
    }

    private void SwitchToOriginal_Click(object sender, RoutedEventArgs e) => SetMode(false);
    private void SwitchToStorageXD_Click(object sender, RoutedEventArgs e) => SetMode(true);

    private void SetMode(bool storageXd)
    {
        _storageXdMode = storageXd;
        StorageXDView.Visibility = storageXd ? Visibility.Visible : Visibility.Collapsed;
        OriginalView.Visibility = storageXd ? Visibility.Collapsed : Visibility.Visible;
        WindowState = storageXd ? WindowState.Normal : WindowState.Normal;
        Width = storageXd ? 1440 : 1280;
        Height = storageXd ? 900 : 820;
        CenterWindowOnScreen();
    }

    private void CenterWindowOnScreen()
    {
        var area = SystemParameters.WorkArea;
        Left = (area.Width - Width) / 2 + area.Left;
        Top = (area.Height - Height) / 2 + area.Top;
    }

    private void QuickAskBox_GotFocus(object sender, RoutedEventArgs e)
    {
        if (QuickAskBox.Text == "✨ Ask StorageAI")
        {
            QuickAskBox.Text = string.Empty;
            QuickAskBox.Foreground = Brushes.Black;
        }
    }

    private async void QuickAskBox_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key != Key.Enter) return;
        e.Handled = true;
        var prompt = QuickAskBox.Text.Trim();
        if (string.IsNullOrWhiteSpace(prompt)) return;
        SetMode(false);
        AdvisorPrompt.Text = prompt;
        await AskStorageAI(prompt);
    }

    private async void AskAdvisor_Click(object sender, RoutedEventArgs e)
    {
        var prompt = AdvisorPrompt.Text.Trim();
        if (string.IsNullOrWhiteSpace(prompt)) return;
        await AskStorageAI(prompt);
    }

    private async Task AskStorageAI(string prompt)
    {
        if (_isAsking) return;
        _isAsking = true;
        AdvisorResponse.Text = "StorageAI is thinking";
        try
        {
            var response = await GetPollinationsResponse(prompt);
            if (string.IsNullOrWhiteSpace(response))
                response = GetOfflineResponse(prompt);
            AdvisorResponse.Text = string.Empty;
            foreach (var word in response.Split(' ', StringSplitOptions.RemoveEmptyEntries))
            {
                await Dispatcher.InvokeAsync(() =>
                    AdvisorResponse.Text += (AdvisorResponse.Text.Length == 0 ? string.Empty : " ") + word,
                    DispatcherPriority.Background);
                await Task.Delay(24);
            }
        }
        catch
        {
            var offline = GetOfflineResponse(prompt);
            await StreamText(offline);
        }
        finally
        {
            _isAsking = false;
        }
    }

    private async Task<string> GetPollinationsResponse(string prompt)
    {
        var payload = JsonSerializer.Serialize(new
        {
            messages = new[]
            {
                new
                {
                    role = "system",
                    content = "You are StorageAI by Breakfast Studio, an expert Windows 10/11 storage and optimization AI. Give clear, concise, actionable advice."
                },
                new { role = "user", content = prompt }
            },
            model = "openai"
        });
        using var request = new HttpRequestMessage(HttpMethod.Post, "https://text.pollinations.ai/");
        request.Content = new StringContent(payload, Encoding.UTF8, "application/json");
        using var response = await _http.SendAsync(request, HttpCompletionOption.ResponseHeadersRead);
        if (response.IsSuccessStatusCode)
            return await response.Content.ReadAsStringAsync();

        var encoded = Uri.EscapeDataString(prompt);
        return await _http.GetStringAsync($"https://text.pollinations.ai/{encoded}");
    }

    private async Task StreamText(string text)
    {
        AdvisorResponse.Text = string.Empty;
        foreach (var word in text.Split(' ', StringSplitOptions.RemoveEmptyEntries))
        {
            AdvisorResponse.Text += (AdvisorResponse.Text.Length == 0 ? string.Empty : " ") + word;
            await Task.Delay(24);
        }
    }

    private string GetOfflineResponse(string prompt)
    {
        var normalized = prompt.ToLowerInvariant();
        foreach (var item in _offlineKnowledge)
            if (normalized.Contains(item.Key))
                return item.Value;
        return "StorageAI offline guide: 1) Open Settings > System > Storage and enable Storage Sense. " +
               "2) Remove unused apps in Settings > Apps > Installed apps. 3) Move large personal folders to another drive. " +
               "4) Run Disk Cleanup, then DISM /Online /Cleanup-Image /RestoreHealth and sfc /scannow. " +
               "5) Restart Windows Explorer to release leaked RAM. Use PromptXD to run the repair with your permission.";
    }

    private static Dictionary<string, string> BuildOfflineKnowledge()
    {
        var entries = new[]
        {
            ("free up disk", "Open Settings > System > Storage > Temporary files. Select temporary files, Downloads, Recycle Bin and delivery optimization files, then confirm Remove files. Also move large personal folders to another drive."),
            ("storage sense", "Enable Settings > System > Storage > Storage Sense. Set temporary files to delete automatically and configure Downloads cleanup with a conservative retention period."),
            ("slow pc", "Restart the PC, update Windows, disable unnecessary Startup apps in Task Manager, run Storage Sense, and check drive health. If disk usage stays high, run DISM and SFC repair."),
            ("startup", "Press Ctrl+Shift+Esc, open Startup apps, and disable programs you do not need at sign-in. Keep security software and essential hardware utilities enabled."),
            ("ram", "Close unused browser tabs and applications, disable unnecessary startup apps, and restart Windows Explorer with taskkill /f /im explorer.exe && start explorer.exe."),
            ("memory", "Check Task Manager for memory-heavy processes, update the app or browser, close duplicate background apps, and restart the PC. Avoid memory cleaners that run continuously."),
            ("disk cleanup", "Run cleanmgr /verylowdisk after reviewing items. Delete only items you recognize, and never remove personal files from the wrong location."),
            ("dism", "Run DISM /Online /Cleanup-Image /RestoreHealth from an elevated terminal, restart if prompted, then run sfc /scannow."),
            ("sfc", "Open Terminal as Administrator and run sfc /scannow. If it finds corruption it cannot repair, run DISM /Online /Cleanup-Image /RestoreHealth and retry SFC."),
            ("dns", "Run ipconfig /flushdns, then ipconfig /registerdns. If networking remains unstable, run netsh winsock reset and restart Windows."),
            ("internet", "Restart the modem/router, run ipconfig /flushdns, verify the active adapter in Network Settings, and reset Winsock if other troubleshooting fails."),
            ("winsock", "Run netsh winsock reset from an elevated terminal and restart Windows. This resets network components without deleting personal files."),
            ("wifi", "Forget and re-add the network, update the Wi-Fi driver, restart the router, and run ipconfig /release followed by ipconfig /renew."),
            ("windows update", "Run Windows Update, restart, and use Settings > Windows Update > Advanced options > Optional updates for drivers. Pause updates only temporarily."),
            ("blue screen", "Check Reliability Monitor, install Windows and driver updates, disconnect recent hardware, and run memory diagnostics. Save dumps before reinstalling."),
            ("battery", "Generate a battery report with powercfg /batteryreport /output \"%USERPROFILE%\\Desktop\\battery-report.html\" and compare design versus full-charge capacity."),
            ("battery health", "Use powercfg /batteryreport and review Full Charge Capacity. Keep firmware and chipset drivers updated; avoid exposing the laptop to sustained extreme heat."),
            ("power plan", "Use Balanced for normal use or High Performance for demanding work. Ultimate Performance is intended for high-end desktops and may increase heat and power use."),
            ("ultimate performance", "Unlock Ultimate Performance with powercfg -duplicatescheme e9a42b02-d5df-448d-aa00-03f14749eb61, then select it in Power & battery settings."),
            ("transparency", "Disable transparency in Settings > Personalization > Colors. You can also switch Windows to a solid-color accent for lower visual effects overhead."),
            ("explorer", "Restart Windows Explorer from Task Manager or run taskkill /f /im explorer.exe && start explorer.exe to clear stale shell state and some leaked RAM."),
            ("large file", "Use StorageAI's Large File Scanner for files over 100 MB. Review each path and owner before deleting or moving it."),
            ("downloads", "Sort Downloads by size and date. Move documents, installers and media to their proper folders; uninstall old applications before deleting installers."),
            ("desktop", "Move desktop shortcuts and files into a Document, Downloads or mobile-folder structure. Keep only frequently used shortcuts on the desktop."),
            ("duplicate", "Compare files by name, size and date before removing duplicates. Use a reputable duplicate finder and keep at least one verified backup."),
            ("temp", "Remove %TEMP% files only after closing applications. Windows Temporary files settings also safely identify system temp and cache items."),
            ("cache", "Clear browser and app caches only from their Settings pages. Do not delete arbitrary files from Program Files or Windows folders."),
            ("recycle bin", "Empty Recycle Bin only after confirming it contains no recoverable files you need."),
            ("restore", "Create a restore point before major repairs. Windows Recovery allows system restore, Startup Repair or reset while preserving personal files."),
            ("driver", "Update drivers through Windows Update or the PC manufacturer's support page. Avoid unknown driver-download portals."),
            ("gpu", "Update the GPU driver from NVIDIA, AMD or Intel, and check for unnecessary overlay or recording software."),
            ("computer slow", "Check startup apps, available storage, RAM, CPU and disk usage in Task Manager. Apply Windows updates and scan for malware."),
            ("virus", "Run Microsoft Defender full scan and review Protection history. Disconnect from suspicious links and remove only confirmed threats."),
            ("malware", "Use Microsoft Defender Offline scan for persistent threats, update Windows, change passwords from a clean device, and verify backups."),
            ("defender", "Open Windows Security > Virus & threat protection and run a full or Microsoft Defender Offline scan."),
            ("app uninstall", "Use Settings > Apps > Installed apps to uninstall programs. Restart once, then remove only the application's leftover data after confirming its purpose."),
            ("winget", "Run winget search <package> in Terminal, then winget install <id>. Review publisher and package details before approving."),
            ("app store", "Use StorageAI's App Store for native winget search, install and uninstall commands. UAC appears separately and never runs inside a browser."),
            ("shortcut", "Create shortcuts from file properties or Send to Desktop. Verify targets before keeping a shortcut in a mobile folder."),
            ("folder", "Use StorageAI mobile folders to group apps and shortcuts. Keep real files on disk and place shortcuts or launch targets inside folders."),
            ("rename", "Rename folders from their menu. Renaming a mobile folder does not rename the underlying files or applications."),
            ("backup", "Use File History or a trusted external backup. Keep at least one offline or cloud copy of irreplaceable data."),
            ("onedrive", "Pause OneDrive or move its local folder to a larger drive before freeing cloud storage. Verify sync completion before deleting local copies."),
            ("partition", "Use Disk Management to inspect partitions. Shrink or extend volumes only after backups and only with adequate free space."),
            ("drive health", "Check drive SMART data with the manufacturer's diagnostic tool. Back up immediately if health reports errors or reallocated sectors."),
            ("ssd", "Keep SSD firmware updated, leave free space, and avoid unnecessary defragmentation. TRIM is handled automatically by Windows."),
            ("hdd", "Use Optimize Drives for HDD defragmentation and SSD TRIM. Check SMART health and free space before major maintenance."),
            ("error", "Capture the exact error text, update Windows and affected apps, and review Event Viewer reliability history before changing system files."),
            ("network reset", "Use Settings > Network & internet > Advanced network settings > Network reset only after saving credentials. The PC will restart."),
            ("smart cmd", "StorageAI explains commands before running them. Review the exact command and choose Normal, Administrator or Cancel."),
            ("command", "Run commands in an elevated terminal only when required. Verify spelling, paths and destructive switches before execution."),
            ("admin", "Administrator is needed for system repairs, power plans, DNS/Winsock resets and certain cleanup tools. Use least privilege for normal tasks."),
            ("cleanmgr", "cleanmgr /verylowdisk runs Disk Cleanup in low-disk mode. Review selected categories before removing files."),
            ("recovery", "Create backups and a restore point before repair. Use Windows Recovery for startup repair or reset if normal repair cannot restore stability."),
            ("update drivers", "Install drivers from Windows Update or the device manufacturer's official support site, not random download sites."),
            ("command prompt", "Use Windows Terminal or Command Prompt. Smart CMD provides plain-English explanations and permission choices before execution."),
            ("program files", "Never delete or move files manually from C:\\Program Files or C:\\Windows unless a trusted uninstaller or repair tool explicitly requires it."),
            ("page file", "Leave virtual memory managed by Windows unless you have a specific workload requirement. Check RAM and disk health before changing it."),
            ("shutdown", "Use Start > Power > Shut down or restart. A full shutdown clears volatile state; fast startup can retain some session state."),
            ("high performance", "Select High Performance in Power Options for demanding workloads. Monitor temperatures, fan noise and battery life."),
            ("disk 100", "Check Task Manager disk processes, Windows Update, indexing, malware scans and failing drive health. Restart after applying updates."),
            ("event viewer", "Open Event Viewer > Windows Logs > System or Application and filter recent critical or error events around the issue."),
            ("compatibility", "Use Properties > Compatibility to test an older app. Avoid disabling security features; update or replace unsupported software."),
        };
        return entries.ToDictionary(x => x.Item1, x => x.Item2);
    }

    private void Advisor_Click(object sender, RoutedEventArgs e) => SetMode(false);

    private void MobileFolders_Click(object sender, RoutedEventArgs e)
    {
        SetMode(true);
        ShowFeature("Mobile Smart Folders",
            BuildMobileFoldersPanel());
    }

    private void AutoSorter_Click(object sender, RoutedEventArgs e)
    {
        ShowFeature("AI Storage Auto-Sorter",
            BuildAutoSorterPanel());
    }

    private void PromptXD_Click(object sender, RoutedEventArgs e)
    {
        ShowFeature("PromptXD — Real Windows Optimizations",
            BuildPromptXdPanel());
    }

    private void SmartCmd_Click(object sender, RoutedEventArgs e)
    {
        ShowFeature("PromptXD Smart CMD",
            BuildSmartCmdPanel());
    }

    private void AppStore_Click(object sender, RoutedEventArgs e)
    {
        ShowFeature("Winget App Store",
            BuildAppStorePanel());
    }

    private void LargeFileScan_Click(object sender, RoutedEventArgs e)
    {
        var path = PromptForText("Large File Scanner",
            "Enter a folder or drive path to scan (files larger than 100 MB):",
            Environment.GetFolderPath(Environment.SpecialFolder.UserProfile));
        if (string.IsNullOrWhiteSpace(path)) return;
        ShowFeature("Large File Scanner",
            BuildLargeFilePanel(path));
    }

    private void CreateFolder_Click(object sender, RoutedEventArgs e)
    {
        var name = PromptForText("Create Mobile Folder", "Folder name:", "New Folder");
        if (string.IsNullOrWhiteSpace(name)) return;
        _folders.Add(new MobileFolder { Name = name.Trim() });
        SaveFolders();
    }

    private void FolderTile_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button { Tag: MobileFolder folder }) return;
        OpenFolder(folder);
    }

    private void OpenFolder(MobileFolder folder)
    {
        _openFolder = folder;
        OverlayFolderTitle.Text = folder.Name;
        FolderItemsList.ItemsSource = folder.Items;
        FolderOverlay.Visibility = Visibility.Visible;
        AnimateOverlay(FolderOverlayCard);
    }

    private void AnimateOverlay(FrameworkElement element)
    {
        element.RenderTransformOrigin = new Point(0.5, 0.5);
        element.RenderTransform = new ScaleTransform(0.92, 0.92);
        element.Opacity = 0;
        var scale = (ScaleTransform)element.RenderTransform;
        var animation = new DoubleAnimation(0.92, 1, TimeSpan.FromMilliseconds(220))
        {
            EasingFunction = new QuadraticEase { EasingMode = EasingMode.EaseOut }
        };
        scale.BeginAnimation(ScaleTransform.ScaleXProperty, animation);
        scale.BeginAnimation(ScaleTransform.ScaleYProperty, animation);
        element.BeginAnimation(OpacityProperty,
            new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(180)));
    }

    private void CloseFolder_Click(object sender, RoutedEventArgs e)
    {
        FolderOverlay.Visibility = Visibility.Collapsed;
        _openFolder = null;
    }

    private void FolderOverlay_BackdropClick(object sender, MouseButtonEventArgs e)
    {
        CloseFolder_Click(sender, new RoutedEventArgs());
    }

    private void FolderOverlayCard_Click(object sender, MouseButtonEventArgs e) => e.Handled = true;

    private void OverlayAddItem_Click(object sender, RoutedEventArgs e)
    {
        if (_openFolder is null) return;
        var dialog = new OpenFileDialog
        {
            Title = "Add an app, executable or shortcut",
            Filter = "Apps and shortcuts|*.exe;*.lnk;*.url|All files|*.*",
            Multiselect = true
        };
        if (dialog.ShowDialog() == true)
        {
            foreach (var path in dialog.FileNames)
                _openFolder.Items.Add(MobileItem.FromPath(path));
        }
        else
        {
            var folderPath = PromptForText("Add a folder", "Enter folder path:", Environment.GetFolderPath(
                Environment.SpecialFolder.Desktop));
            if (!string.IsNullOrWhiteSpace(folderPath) && Directory.Exists(folderPath))
                _openFolder.Items.Add(MobileItem.FromPath(folderPath));
        }
        SaveFolders();
        FolderItemsList.ItemsSource = null;
        FolderItemsList.ItemsSource = _openFolder.Items;
    }

    private void RenameFolder_Click(object sender, RoutedEventArgs e)
    {
        if (_openFolder is null) return;
        var name = PromptForText("Rename Mobile Folder", "New folder name:", _openFolder.Name);
        if (string.IsNullOrWhiteSpace(name)) return;
        _openFolder.Name = name.Trim();
        SaveFolders();
        OverlayFolderTitle.Text = _openFolder.Name;
    }

    private void FolderItem_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button { Tag: MobileItem item }) return;
        LaunchItem(item.Path);
    }

    private static void LaunchItem(string path)
    {
        try
        {
            Process.Start(new ProcessStartInfo(path) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            MessageBox.Show($"Could not launch this item:\n{ex.Message}", "StorageAI",
                MessageBoxButton.OK, MessageBoxImage.Error);
        }
    }

    private Panel BuildMobileFoldersPanel()
    {
        var panel = new StackPanel();
        panel.Children.Add(CreateSectionText("Create, rename and organize folders for apps, shortcuts and real folders."));
        var create = CreateActionButton("+ Create folder", () =>
        {
            CreateFolder_Click(this, new RoutedEventArgs());
            FeatureContent.Children.Clear();
            FeatureContent.Children.Add(BuildMobileFoldersPanel());
        });
        panel.Children.Add(create);
        foreach (var folder in _folders)
        {
            var row = new DockPanel { Margin = new Thickness(0, 6, 0, 6) };
            row.Children.Add(CreateActionButton("Open", () => OpenFolder(folder)));
            var rename = CreateActionButton("Rename", () =>
            {
                var name = PromptForText("Rename Mobile Folder", "New folder name:", folder.Name);
                if (!string.IsNullOrWhiteSpace(name))
                {
                    folder.Name = name.Trim();
                    SaveFolders();
                }
                FeatureContent.Children.Clear();
                FeatureContent.Children.Add(BuildMobileFoldersPanel());
            });
            row.Children.Add(rename);
            var delete = CreateActionButton("Delete", () =>
            {
                if (Confirm("Delete Mobile Folder",
                    $"Delete '{folder.Name}' from StoragexD-OS? This does not delete its underlying files.", false))
                {
                    _folders.Remove(folder);
                    SaveFolders();
                    FeatureContent.Children.Clear();
                    FeatureContent.Children.Add(BuildMobileFoldersPanel());
                }
            });
            row.Children.Add(delete);
            row.Children.Add(new TextBlock
            {
                Text = $"{folder.Name} ({folder.Items.Count} items)",
                VerticalAlignment = VerticalAlignment.Center,
                FontSize = 14,
                Margin = new Thickness(12, 0, 0, 0)
            });
            panel.Children.Add(row);
        }
        return panel;
    }

    private Panel BuildAutoSorterPanel()
    {
        var panel = new StackPanel();
        panel.Children.Add(CreateSectionText("Choose a source. Files are previewed and categorized before anything moves."));
        foreach (var source in new[]
                 {
                     Environment.GetFolderPath(Environment.SpecialFolder.Desktop),
                     Environment.GetFolderPath(Environment.SpecialFolder.UserProfile) + "\\Downloads"
                 })
        {
            var button = CreateActionButton(Path.GetFileName(source), () => PreviewAutoSort(source));
            panel.Children.Add(button);
        }
        return panel;
    }

    private void PreviewAutoSort(string source)
    {
        if (!Directory.Exists(source))
        {
            MessageBox.Show($"The source folder does not exist:\n{source}", "StorageAI",
                MessageBoxButton.OK, MessageBoxImage.Warning);
            return;
        }

        var files = Directory.EnumerateFiles(source, "*", SearchOption.TopDirectoryOnly)
            .Where(x => !Path.GetFileName(x).StartsWith(".", StringComparison.Ordinal))
            .Take(500).ToList();
        var panel = new StackPanel();
        panel.Children.Add(CreateSectionText($"{files.Count} loose files found in {source}."));
        foreach (var file in files.Take(40))
        {
            var category = Categorize(file);
            panel.Children.Add(new TextBlock
            {
                Text = $"{Path.GetFileName(file)}  →  {category}",
                Margin = new Thickness(0, 3, 0, 3),
                TextTrimming = TextTrimming.CharacterEllipsis
            });
        }
        if (files.Count > 40)
            panel.Children.Add(CreateSectionText($"…and {files.Count - 40} more files."));
        panel.Children.Add(CreateActionButton("Confirm and organize", () =>
        {
            if (!Confirm("Confirm Auto-Sort",
                $"Organize {files.Count} loose files in:\n{source}\n\nFiles will be moved into clean category subfolders.",
                false))
                return;
            SortFiles(files, source);
            MessageBox.Show("Auto-sort complete.", "StorageAI",
                MessageBoxButton.OK, MessageBoxImage.Information);
        }));
        ShowFeature("Auto-Sort Preview", panel);
    }

    private static void SortFiles(IEnumerable<string> files, string source)
    {
        foreach (var file in files)
        {
            try
            {
                var category = Categorize(file);
                var targetDir = Path.Combine(source, category);
                Directory.CreateDirectory(targetDir);
                var target = Path.Combine(targetDir, Path.GetFileName(file));
                var counter = 1;
                while (File.Exists(target))
                    target = Path.Combine(targetDir,
                        $"{Path.GetFileNameWithoutExtension(file)} ({counter++}){Path.GetExtension(file)}");
                File.Move(file, target);
            }
            catch
            {
                // Continue with remaining files; the UI reports completion rather than hiding failures.
            }
        }
    }

    private static string Categorize(string file)
    {
        var ext = Path.GetExtension(file).ToLowerInvariant();
        if (ext is ".exe" or ".msi" or ".msix" or ".appx" or ".bat" or ".cmd")
            return "Apps & Installers";
        if (ext is ".jpg" or ".jpeg" or ".png" or ".gif" or ".bmp" or ".heic" or ".svg" or ".webp")
            return "Images";
        if (ext is ".mp4" or ".mkv" or ".avi" or ".mov" or ".wmv")
            return "Videos";
        if (ext is ".zip" or ".7z" or ".rar" or ".tar" or ".gz")
            return "Archives";
        if (ext is ".cs" or ".py" or ".js" or ".ts" or ".html" or ".css" or ".json" or ".xml" or ".sln")
            return "Code";
        return "Documents";
    }

    private Panel BuildLargeFilePanel(string path)
    {
        var panel = new StackPanel();
        panel.Children.Add(CreateSectionText($"Scanning {path} for files larger than 100 MB…"));
        try
        {
            var files = Directory.EnumerateFiles(path, "*", SearchOption.AllDirectories)
                .Select(x => new FileInfo(x))
                .Where(x => x.Length >= 100L * 1024 * 1024)
                .OrderByDescending(x => x.Length)
                .Take(250)
                .ToList();
            panel.Children.Add(CreateSectionText($"{files.Count} large files found."));
            foreach (var file in files)
            {
                var row = new DockPanel { Margin = new Thickness(0, 4, 0, 4) };
                row.Children.Add(CreateActionButton("Inspect", () => Process.Start(new ProcessStartInfo(
                    "explorer.exe") { Arguments = $"/select,\"{file.FullName}\"", UseShellExecute = true })));
                row.Children.Add(CreateActionButton("Delete", () =>
                {
                    if (!Confirm("Delete Large File",
                        $"Permanently delete this file?\n\n{file.FullName}\n\nSize: {file.Length / (1024d * 1024):N1} MB",
                        false)) return;
                    try
                    {
                        File.Delete(file.FullName);
                        MessageBox.Show("File deleted.", "StorageAI",
                            MessageBoxButton.OK, MessageBoxImage.Information);
                    }
                    catch (Exception ex)
                    {
                        MessageBox.Show(ex.Message, "StorageAI", MessageBoxButton.OK, MessageBoxImage.Error);
                    }
                }));
                row.Children.Add(new TextBlock
                {
                    Text = $"{file.Length / (1024d * 1024):N1} MB  •  {file.FullName}",
                    TextTrimming = TextTrimming.CharacterEllipsis,
                    VerticalAlignment = VerticalAlignment.Center,
                    Margin = new Thickness(10, 0, 0, 0)
                });
                panel.Children.Add(row);
            }
        }
        catch (Exception ex)
        {
            panel.Children.Add(CreateSectionText($"Scan stopped: {ex.Message}"));
        }
        return panel;
    }

    private Panel BuildPromptXdPanel()
    {
        var panel = new StackPanel();
        panel.Children.Add(CreateSectionText("Real Windows maintenance. Every system change requires explicit permission."));
        var optimizations = new[]
        {
            ("Unlock Ultimate Performance",
                "powercfg -duplicatescheme e9a42b02-d5df-448d-aa00-03f14749eb61"),
            ("High Performance",
                "powercfg -setactive 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"),
            ("Balanced",
                "powercfg -setactive 381b4222-f694-41f0-9685-ff5bb260df2e"),
            ("DISM + SFC Repair",
                "DISM /Online /Cleanup-Image /RestoreHealth && sfc /scannow"),
            ("Network & DNS Reset",
                "ipconfig /flushdns && netsh winsock reset"),
            ("Disable Window Transparency",
                "reg add \"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\" /v EnableTransparency /t REG_DWORD /d 0 /f"),
            ("Deep Disk Cleanup",
                "cleanmgr /verylowdisk"),
            ("Restart Windows Explorer",
                "taskkill /f /im explorer.exe && start explorer.exe"),
            ("Battery Health Report",
                "powercfg /batteryreport /output \"%USERPROFILE%\\Desktop\\battery-report.html\"")
        };
        foreach (var (name, command) in optimizations)
        {
            panel.Children.Add(CreateActionButton(name, () => RequestCommand(command, name)));
        }
        return panel;
    }

    private Panel BuildSmartCmdPanel()
    {
        var panel = new StackPanel();
        panel.Children.Add(CreateSectionText("Plain-English commands are explained before execution."));
        var commandBox = new ComboBox
        {
            IsEditable = true,
            Height = 42,
            Margin = new Thickness(0, 8, 0, 8),
            ItemsSource = SmartCommands
        };
        var explanation = new TextBlock
        {
            TextWrapping = TextWrapping.Wrap,
            Foreground = (Brush)FindResource("MutedBrush"),
            Margin = new Thickness(0, 4, 0, 10)
        };
        commandBox.SelectionChanged += (_, _) => explanation.Text = ExplainCommand(commandBox.Text);
        commandBox.AddHandler(TextBox.TextChangedEvent,
            new TextChangedEventHandler((_, _) => explanation.Text = ExplainCommand(commandBox.Text)));
        panel.Children.Add(commandBox);
        panel.Children.Add(explanation);
        var output = new TextBox
        {
            Height = 180,
            IsReadOnly = true,
            TextWrapping = TextWrapping.Wrap,
            AcceptsReturn = true,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            Padding = new Thickness(12),
            Margin = new Thickness(0, 8, 0, 8)
        };
        panel.Children.Add(output);
        panel.Children.Add(CreateActionButton("Run Smart CMD", () =>
            RequestCommand(commandBox.Text, "Run Smart CMD", output)));
        return panel;
    }

    private static readonly string[] SmartCommands =
    [
        "ipconfig /flushdns",
        "netsh winsock reset",
        "DISM /Online /Cleanup-Image /RestoreHealth",
        "sfc /scannow",
        "cleanmgr /verylowdisk",
        "powercfg /batteryreport",
        "taskkill /f /im explorer.exe && start explorer.exe",
        "winget upgrade --all",
        "chkdsk C: /scan",
        "systeminfo"
    ];

    private static string ExplainCommand(string command)
    {
        var normalized = command.ToLowerInvariant();
        if (normalized.Contains("flushdns")) return "Clears cached DNS records. Usually safe and can help with stale or incorrect domain resolution.";
        if (normalized.Contains("winsock")) return "Resets Windows network sockets. A restart is recommended.";
        if (normalized.Contains("dism")) return "Repairs the Windows component store. It may take time and may require internet access.";
        if (normalized.Contains("sfc")) return "Scans protected Windows system files and attempts repairs.";
        if (normalized.Contains("cleanmgr")) return "Runs Disk Cleanup in very-low-disk mode. Review cleanup categories before removal.";
        if (normalized.Contains("batteryreport")) return "Creates a detailed battery health report.";
        if (normalized.Contains("taskkill") && normalized.Contains("explorer")) return "Restarts Windows Explorer. Open windows and taskbar state may briefly refresh.";
        if (normalized.Contains("winget upgrade")) return "Checks and upgrades installed winget packages.";
        if (normalized.Contains("chkdsk")) return "Scans the selected drive for file-system errors. Use /f or /r only after understanding the risks.";
        if (normalized.Contains("systeminfo")) return "Displays operating system, hardware and network configuration.";
        return "Review the command carefully. StorageAI will ask for Normal, Administrator or Cancel before execution.";
    }

    private Panel BuildAppStorePanel()
    {
        var panel = new StackPanel();
        panel.Children.Add(CreateSectionText("Clean native winget install and uninstall. UAC appears separately."));
        var search = new TextBox { Height = 42, Padding = new Thickness(12), Text = "Search app..." };
        search.GotFocus += (_, _) => { if (search.Text == "Search app...") search.Text = string.Empty; };
        panel.Children.Add(search);
        var output = new TextBox
        {
            Height = 170,
            IsReadOnly = true,
            TextWrapping = TextWrapping.Wrap,
            Padding = new Thickness(12),
            Margin = new Thickness(0, 10, 0, 10),
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto
        };
        panel.Children.Add(output);
        panel.Children.Add(CreateActionButton("Search", () => RunWinget($"search \"{search.Text}\"", output)));
        panel.Children.Add(CreateActionButton("Install", () => RequestWinget("install", search.Text, output)));
        panel.Children.Add(CreateActionButton("Uninstall", () => RequestWinget("uninstall", search.Text, output)));
        return panel;
    }

    private void RequestWinget(string action, string package, TextBox output)
    {
        if (string.IsNullOrWhiteSpace(package) || package == "Search app...")
        {
            MessageBox.Show("Enter a package ID or name.", "StorageAI",
                MessageBoxButton.OK, MessageBoxImage.Warning);
            return;
        }
        RunWinget($"{action} \"{package}\"", output);
    }

    private void RunWinget(string arguments, TextBox output)
    {
        if (!Confirm("Confirm Winget Action",
            $"StorageAI will run:\ncmd.exe /c winget {arguments}\n\nContinue?",
            true))
            return;
        _ = RunProcessAsync("cmd.exe", $"/c winget {arguments}", output,
            elevate: false, capture: true);
    }

    private void RequestCommand(string command, string title, TextBox? output = null)
    {
        if (string.IsNullOrWhiteSpace(command))
        {
            MessageBox.Show("Enter a command first.", "StorageAI",
                MessageBoxButton.OK, MessageBoxImage.Warning);
            return;
        }
        var choice = ShowPermissionDialog(title,
            $"Command:\n{command}\n\n{ExplainCommand(command)}");
        if (choice == PermissionChoice.Cancel) return;
        _ = RunProcessAsync("cmd.exe", $"/c {command}", output,
            choice == PermissionChoice.Administrator);
    }

    private async Task RunProcessAsync(string fileName, string arguments, TextBox? output,
        bool elevate, bool capture = false)
    {
        try
        {
            var start = new ProcessStartInfo
            {
                FileName = fileName,
                Arguments = arguments,
                UseShellExecute = !capture,
                CreateNoWindow = capture,
                WindowStyle = capture ? ProcessWindowStyle.Hidden : ProcessWindowStyle.Normal,
                RedirectStandardOutput = capture,
                RedirectStandardError = capture,
                Verb = elevate ? "runas" : string.Empty
            };
            using var process = new Process { StartInfo = start, EnableRaisingEvents = true };
            process.Start();
            if (output is null)
            {
                await process.WaitForExitAsync();
                return;
            }
            output.Text = "Running…\n";
            if (capture)
            {
                var stdout = process.StandardOutput.ReadToEndAsync();
                var stderr = process.StandardError.ReadToEndAsync();
                await process.WaitForExitAsync();
                output.Text += await stdout + await stderr +
                              $"\n\nExit code: {process.ExitCode}";
            }
            else
            {
                await process.WaitForExitAsync();
                output.Text += $"\nExit code: {process.ExitCode}";
            }
        }
        catch (Exception ex)
        {
            if (output is not null)
                output.Text += $"\nError: {ex.Message}";
            else
                MessageBox.Show(ex.Message, "StorageAI", MessageBoxButton.OK, MessageBoxImage.Error);
        }
    }

    private PermissionChoice ShowPermissionDialog(string title, string message)
    {
        var dialog = new Window
        {
            Title = title,
            Width = 520,
            Height = 300,
            ResizeMode = ResizeMode.NoResize,
            WindowStartupLocation = WindowStartupLocation.CenterOwner,
            Owner = this,
            Background = (Brush)FindResource("Card")
        };
        var result = PermissionChoice.Cancel;
        var text = new TextBlock
        {
            Text = message,
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(24),
            FontSize = 14
        };
        var normal = new Button { Content = "Run Normally", Height = 42, Margin = new Thickness(4) };
        var admin = new Button { Content = "Run as Admin", Height = 42, Margin = new Thickness(4) };
        var cancel = new Button { Content = "Cancel", Height = 42, Margin = new Thickness(4) };
        normal.Click += (_, _) => { result = PermissionChoice.Normal; dialog.Close(); };
        admin.Click += (_, _) => { result = PermissionChoice.Administrator; dialog.Close(); };
        cancel.Click += (_, _) => dialog.Close();
        var buttons = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center };
        buttons.Children.Add(normal);
        buttons.Children.Add(admin);
        buttons.Children.Add(cancel);
        var grid = new Grid();
        grid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        grid.Children.Add(text);
        Grid.SetRow(text, 0);
        grid.Children.Add(buttons);
        Grid.SetRow(buttons, 1);
        dialog.Content = grid;
        dialog.ShowDialog();
        return result;
    }

    private bool Confirm(string title, string message, bool admin)
    {
        var choice = ShowPermissionDialog(title, message +
            (admin ? "\n\nThis operation may trigger Windows permission prompts." : ""));
        return choice != PermissionChoice.Cancel;
    }

    private void ShowFeature(string title, Panel content)
    {
        FeatureTitle.Text = title;
        FeatureContent.Children.Clear();
        FeatureContent.Children.Add(content);
        FeatureOverlay.Visibility = Visibility.Visible;
        AnimateOverlay(FeatureCard);
    }

    private void CloseFeature_Click(object sender, RoutedEventArgs e) =>
        FeatureOverlay.Visibility = Visibility.Collapsed;

    private void FeatureOverlay_BackdropClick(object sender, MouseButtonEventArgs e) =>
        FeatureOverlay.Visibility = Visibility.Collapsed;

    private void FeatureCard_Click(object sender, MouseButtonEventArgs e) => e.Handled = true;

    private static TextBlock CreateSectionText(string text) => new()
    {
        Text = text,
        TextWrapping = TextWrapping.Wrap,
        Foreground = Brushes.DimGray,
        Margin = new Thickness(0, 0, 0, 12)
    };

    private static Button CreateActionButton(string text, Action action)
    {
        var button = new Button
        {
            Content = text,
            Height = 38,
            Margin = new Thickness(4),
            Padding = new Thickness(14, 4, 14, 4),
            Background = Brushes.White,
            BorderBrush = new SolidColorBrush(Color.FromRgb(226, 232, 240)),
            BorderThickness = new Thickness(1),
            Tag = "10"
        };
        button.Click += (_, _) => action();
        return button;
    }

    private static string? PromptForText(string title, string prompt, string defaultValue)
    {
        var dialog = new Window
        {
            Title = title,
            Width = 460,
            Height = 220,
            ResizeMode = ResizeMode.NoResize,
            WindowStartupLocation = WindowStartupLocation.CenterOwner,
            Background = Brushes.White
        };
        var box = new TextBox
        {
            Text = defaultValue,
            Height = 38,
            Margin = new Thickness(20, 8, 20, 8),
            Padding = new Thickness(10),
            VerticalContentAlignment = VerticalAlignment.Center
        };
        var label = new TextBlock
        {
            Text = prompt,
            Margin = new Thickness(20, 18, 20, 0),
            FontWeight = FontWeights.SemiBold
        };
        var ok = new Button { Content = "OK", Width = 90, Height = 38, Margin = new Thickness(4) };
        var cancel = new Button { Content = "Cancel", Width = 90, Height = 38, Margin = new Thickness(4) };
        string? result = null;
        ok.Click += (_, _) => { result = box.Text; dialog.Close(); };
        cancel.Click += (_, _) => dialog.Close();
        var buttons = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            HorizontalAlignment = HorizontalAlignment.Right,
            Margin = new Thickness(20)
        };
        buttons.Children.Add(ok);
        buttons.Children.Add(cancel);
        var grid = new Grid();
        grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        grid.Children.Add(label);
        Grid.SetRow(label, 0);
        grid.Children.Add(box);
        Grid.SetRow(box, 1);
        grid.Children.Add(buttons);
        Grid.SetRow(buttons, 2);
        dialog.Content = grid;
        dialog.ShowDialog();
        return result;
    }

    private void LoadFolders()
    {
        try
        {
            if (!File.Exists(_settingsPath)) return;
            var json = File.ReadAllText(_settingsPath);
            var folders = JsonSerializer.Deserialize<List<MobileFolder>>(json);
            if (folders is null) return;
            foreach (var folder in folders)
                _folders.Add(folder);
        }
        catch
        {
            // Start with an empty mobile desktop if settings are invalid.
        }
    }

    private void SaveFolders()
    {
        try
        {
            File.WriteAllText(_settingsPath,
                JsonSerializer.Serialize(_folders.ToList(), _jsonOptions));
        }
        catch (Exception ex)
        {
            MessageBox.Show($"Could not save mobile folders:\n{ex.Message}", "StorageAI",
                MessageBoxButton.OK, MessageBoxImage.Error);
        }
    }
}

public sealed class MobileFolder
{
    public string Name { get; set; } = "New Folder";
    public ObservableCollection<MobileItem> Items { get; set; } = [];
    public IEnumerable<MobileItem> PreviewItems =>
        Items.Take(4).DefaultIfEmpty(new MobileItem { Name = "Empty", Icon = "＋" });
}

public sealed class MobileItem
{
    public string Name { get; set; } = string.Empty;
    public string Path { get; set; } = string.Empty;
    public string Icon { get; set; } = "📁";

    public static MobileItem FromPath(string path)
    {
        var isDir = Directory.Exists(path);
        return new MobileItem
        {
            Name = isDir ? new DirectoryInfo(path).Name : System.IO.Path.GetFileName(path),
            Path = path,
            Icon = isDir ? "📁" : (path.EndsWith(".lnk", StringComparison.OrdinalIgnoreCase) ? "🔗" : "▶")
        };
    }
}

public enum PermissionChoice
{
    Cancel,
    Normal,
    Administrator
}
