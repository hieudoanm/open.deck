using System.Collections.ObjectModel;
using System.Diagnostics;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using Microsoft.Win32;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using QRCoder;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;
using Windows.Storage.Streams;
using Windows.UI;

namespace OpenDeckWinUI;

public sealed partial class MainWindow : Window
{
    private sealed class DeviceItem
    {
        public string Name { get; set; } = "";
        public string Addr { get; set; } = "";
        public long Id { get; set; }
    }

    private sealed class ActionItem
    {
        public string Name { get; set; } = "";
        public string Kind { get; set; } = "";
    }

    private sealed class AppItem
    {
        public string Name { get; set; } = "";
        public string Subtitle { get; set; } = "";
        public string? LaunchTarget { get; set; }
        public string? LaunchArgs { get; set; }
        public string? UninstallString { get; set; }
    }

    private sealed class PkgItem
    {
        public string Name { get; set; } = "";
        public string Id { get; set; } = "";
        public string Version { get; set; } = "";
        public string Available { get; set; } = "";
        /// install | upgrade | uninstall
        public string Action { get; set; } = "Install";
        public string Subtitle =>
            Action == "Upgrade"
                ? $"{Id} · {Version} → {Available}"
                : $"{Id} · {Version}";
    }

    private sealed class SvcItem
    {
        public string Name { get; set; } = "";
        public string State { get; set; } = "";
        public bool CanStart => State == "Stopped";
        public bool CanStop => State == "Running";
    }

    private Process? _server;
    private CancellationTokenSource? _readCts;
    private string? _token;
    private readonly HttpClient _http = new() { Timeout = TimeSpan.FromSeconds(3) };
    private readonly ObservableCollection<DeviceItem> _devices = new();
    private readonly ObservableCollection<ActionItem> _actions = new();
    private readonly ObservableCollection<string> _log = new();
    private readonly ObservableCollection<AppItem> _apps = new();
    private readonly ObservableCollection<PkgItem> _pkgs = new();
    private readonly ObservableCollection<SvcItem> _services = new();
    private List<AppItem> _allApps = new();
    private List<SvcItem> _allServices = new();
    private bool _wingetAvailable;
    private Timer? _pollTimer;
    private string? _serverPath;

    public MainWindow()
    {
        InitializeComponent();
        ExtendsContentIntoTitleBar = true;
        DevicesList.ItemsSource = _devices;
        ActionsList.ItemsSource = _actions;
        LogList.ItemsSource = _log;
        AppsList.ItemsSource = _apps;
        PkgList.ItemsSource = _pkgs;
        ServicesList.ItemsSource = _services;
        AppsFilterBox.TextChanged += (_, _) => ApplyAppsFilter();
        SvcFilterBox.TextChanged += (_, _) => ApplySvcFilter();
        LoadSettings();
        RefreshServerPath();
        BinaryText.Text = _serverPath ?? "not found";
        _ = LoadAppsAsync();
        _ = LoadServicesAsync();
        _ = InitWingetAsync();
        _pollTimer = new Timer(_ => DispatcherQueue.TryEnqueue(PollStatus), null,
            TimeSpan.FromSeconds(2), TimeSpan.FromSeconds(2));
        Closed += (_, _) =>
        {
            _pollTimer?.Dispose();
            RemoveTrayIcon();
        };
        QualitySlider.ValueChanged += (_, _) =>
            QualityText.Text = ((int)QualitySlider.Value).ToString();
        Activated += (_, e) =>
        {
            // First activation: the HWND exists, so the tray icon can be created.
            if (e.WindowActivationState != WindowActivationState.Deactivated && _trayHwnd == IntPtr.Zero)
                InitTrayIcon();
        };
    }

    // ---------- Settings persistence (ApplicationData.LocalSettings) ----------

    private static ApplicationDataContainer Settings =>
        ApplicationData.Current.LocalSettings;

    private void LoadSettings()
    {
        PortBox.Value = GetD("port", 47821);
        FpsBox.Value = GetD("fps", 15);
        QualitySlider.Value = GetD("quality", 70);
        QualityText.Text = ((int)QualitySlider.Value).ToString();
        WidthBox.Value = GetD("maxwidth", 1280);
        CustomTokenBox.Text = GetS("token", "");
    }

    private static double GetD(string key, double fallback) =>
        Settings.Values.TryGetValue(key, out var v) && v is double d ? d : fallback;

    private static string GetS(string key, string fallback) =>
        Settings.Values.TryGetValue(key, out var v) && v is string s ? s : fallback;

    private void SaveSettings()
    {
        Settings.Values["port"] = PortBox.Value;
        Settings.Values["fps"] = FpsBox.Value;
        Settings.Values["quality"] = (int)(QualitySlider.Value);
        Settings.Values["maxwidth"] = WidthBox.Value;
        Settings.Values["token"] = CustomTokenBox.Text ?? "";
    }

    private int Port => PortBox.Value is double p ? (int)p : 47821;
    private int Fps => FpsBox.Value is double f ? (int)f : 15;
    private int Quality => (int)(QualitySlider.Value);
    private int MaxWidth => WidthBox.Value is double w ? (int)w : 1280;

    // ---------- Server lifecycle ----------

    private void ToggleButton_Click(object sender, RoutedEventArgs e)
    {
        if (_server is null) StartServer();
        else StopServer();
    }

    private void RescanButton_Click(object sender, RoutedEventArgs e) => RefreshServerPath();

    private void RefreshServerPath()
    {
        _serverPath = FindServerBinary();
        BinaryText.Text = _serverPath ?? "not found — set OPENSDECK_SERVER or build crates/open-deck-server/";
        ToggleButton.IsEnabled = _serverPath is not null || _server is not null;
    }

    private void StartServer()
    {
        SaveSettings();
        var binary = _serverPath ?? FindServerBinary();
        if (binary is null)
        {
            AppendLog("error: open-deck-server not found");
            return;
        }
        var args = $"--port {Port} --fps {Fps} --quality {Quality} --max-width {MaxWidth}";
        var custom = CustomTokenBox.Text.Trim();
        if (custom.Length > 0) args += $" --token {custom}";

        var psi = new ProcessStartInfo(binary)
        {
            Arguments = args,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            UseShellExecute = false,
            CreateNoWindow = true,
        };
        _server = new Process { StartInfo = psi, EnableRaisingEvents = true };
        _server.Exited += (_, _) => DispatcherQueue.TryEnqueue(() =>
        {
            _server = null;
            UpdateRunningUi(false, "Exited");
            AppendLog("Server process exited");
        });
        try
        {
            _server.Start();
        }
        catch (Exception ex)
        {
            AppendLog($"error: failed to start: {ex.Message}");
            _server = null;
            return;
        }
        UpdateRunningUi(true, $"Running (pid {_server.Id})");
        AppendLog($"Launched {binary}");

        _readCts = new CancellationTokenSource();
        _ = ReadStreamAsync(_server.StandardOutput, isErr: false, _readCts.Token);
        _ = ReadStreamAsync(_server.StandardError, isErr: true, _readCts.Token);
    }

    private async Task ReadStreamAsync(StreamReader reader, bool isErr, CancellationToken ct)
    {
        try
        {
            while (!ct.IsCancellationRequested)
            {
                var line = await reader.ReadLineAsync(ct);
                if (line is null) break;
                var trimmed = line.Trim();
                if (trimmed.Length == 0) continue;
                var token = ParseToken(trimmed);
                if (token is not null)
                {
                    _token = token;
                    DispatcherQueue.TryEnqueue(() =>
                    {
                        TokenBox.Text = token;
                        ShowQr(token);
                    });
                }
                else if (trimmed.StartsWith("Monitor"))
                {
                    var v = trimmed[(trimmed.IndexOf(':') + 1)..].Trim();
                    DispatcherQueue.TryEnqueue(() => MonitorText.Text = v);
                }
                DispatcherQueue.TryEnqueue(() => AppendLog(trimmed));
            }
        }
        catch (OperationCanceledException) { }
    }

    private void StopServer()
    {
        _readCts?.Cancel();
        try { _server?.Kill(entireProcessTree: true); } catch { }
        _server?.Dispose();
        _server = null;
        UpdateRunningUi(false, "Stopped");
        _devices.Clear();
        ClientsText.Text = "0";
    }

    private void UpdateRunningUi(bool running, string status)
    {
        StatusText.Text = status;
        StateBadge.Text = running ? "Running" : "Stopped";
        StateDot.Fill = running
            ? new SolidColorBrush(Color.FromArgb(255, 34, 197, 94))
            : new SolidColorBrush(Color.FromArgb(255, 136, 136, 136));
        FooterDot.Fill = StateDot.Fill;
        ToggleButton.Content = running ? "Stop server" : "Start server";
        PortBox.IsEnabled = !running;
        FpsBox.IsEnabled = !running;
        QualitySlider.IsEnabled = !running;
        WidthBox.IsEnabled = !running;
        CustomTokenBox.IsEnabled = !running;
    }

    // ---------- Polling: /status, /devices, /actions ----------

    /// API URL with the pairing token attached — every endpoint requires it.
    private string ApiUrl(string path) =>
        $"http://127.0.0.1:{Port}/{path}" +
        (_token is { Length: > 0 } t ? $"?token={Uri.EscapeDataString(t)}" : "");

    private async void PollStatus()
    {
        if (_server is null) return;
        try
        {
            var statusJson = await _http.GetStringAsync(ApiUrl("status"));
            using var doc = JsonDocument.Parse(statusJson);
            var root = doc.RootElement;
            ClientsText.Text = root.GetProperty("clients").GetInt32().ToString();
            var w = root.GetProperty("desktop_width").GetInt32();
            var h = root.GetProperty("desktop_height").GetInt32();
            MonitorText.Text = $"{w}x{h}";

            // Compact host meter from the embedded stats snapshot.
            if (root.TryGetProperty("stats", out var st) &&
                st.ValueKind == JsonValueKind.Object)
            {
                var cpu = GetDouble(st, "cpu_percent");
                SetHostMeter(HostCpuText, HostCpuBar,
                    cpu.HasValue ? $"CPU {cpu:F0}%" : "CPU –",
                    cpu ?? 0);

                var memUsed = GetLong(st, "mem_used");
                var memTotal = GetLong(st, "mem_total");
                var memPct = memUsed.HasValue && memTotal > 0
                    ? memUsed.Value * 100.0 / memTotal.Value : (double?)null;
                SetHostMeter(HostMemText, HostMemBar,
                    memPct.HasValue ? $"{Gb(memUsed!.Value)} / {Gb(memTotal!.Value)} GB" : "RAM –",
                    memPct ?? 0);

                var diskUsed = GetLong(st, "disk_used");
                var diskTotal = GetLong(st, "disk_total");
                var diskPct = diskUsed.HasValue && diskTotal > 0
                    ? diskUsed.Value * 100.0 / diskTotal.Value : (double?)null;
                SetHostMeter(HostDiskText, HostDiskBar,
                    diskPct.HasValue ? $"Disk {diskPct:F0}%" : "Disk –",
                    diskPct ?? 0);
            }

            var devicesJson = await _http.GetStringAsync(ApiUrl("devices"));
            var list = JsonSerializer.Deserialize<List<DeviceItem>>(devicesJson,
                new JsonSerializerOptions { PropertyNameCaseInsensitive = true }) ?? new();
            _devices.Clear();
            foreach (var d in list) _devices.Add(d);
            NoDevicesText.Visibility = _devices.Count == 0
                ? Visibility.Visible : Visibility.Collapsed;
        }
        catch { /* server not up yet */ }

        try
        {
            var actionsJson = await _http.GetStringAsync(ApiUrl("actions"));
            var list = JsonSerializer.Deserialize<List<ActionItem>>(actionsJson,
                new JsonSerializerOptions { PropertyNameCaseInsensitive = true }) ?? new();
            if (_actions.Count != list.Count ||
                !_actions.Select(a => a.Name).SequenceEqual(list.Select(a => a.Name)))
            {
                _actions.Clear();
                foreach (var a in list) _actions.Add(a);
            }
            NoActionsText.Visibility = _actions.Count == 0
                ? Visibility.Visible : Visibility.Collapsed;
        }
        catch { }
    }

    private static double? GetDouble(JsonElement obj, string name) =>
        obj.TryGetProperty(name, out var el) && el.ValueKind == JsonValueKind.Number
            ? el.GetDouble() : null;

    private static long? GetLong(JsonElement obj, string name) =>
        obj.TryGetProperty(name, out var el) && el.ValueKind == JsonValueKind.Number
            ? el.GetInt64() : null;

    private static double Gb(long bytes) => bytes / 1073741824.0;

    private void SetHostMeter(TextBlock text, ProgressBar bar, string label, double pct)
    {
        text.Text = label;
        bar.Value = Math.Clamp(pct, 0, 100);
    }

    private async void DisconnectButton_Click(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: long id } && _token is not null)
        {
            try { await _http.PostAsync(ApiUrl($"devices/{id}/disconnect"), null); }
            catch { }
        }
    }

    private async void ActionButton_Click(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string name } && _token is not null)
        {
            try
            {
                var resp = await _http.PostAsync(
                    $"http://127.0.0.1:{Port}/actions/run?token={Uri.EscapeDataString(_token)}",
                    new StringContent(JsonSerializer.Serialize(new { name }), Encoding.UTF8, "application/json"));
                AppendLog($"action '{name}': {(int)resp.StatusCode}");
            }
            catch (Exception ex) { AppendLog($"action '{name}' failed: {ex.Message}"); }
        }
    }

    // ---------- Pairing ----------

    private void CopyButton_Click(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrEmpty(_token)) return;
        var dp = new DataPackage { RequestedOperation = DataPackageOperation.Copy };
        dp.SetText(_token);
        Clipboard.SetContent(dp);
    }

    private void ShowQr(string token)
    {
        // tls_port = server TLS port (defaults to --port + 1) so current
        // phone apps can pair over wss/https.
        var payload = $"opendeck://connect?host={LanIp()}&port={Port}&tls_port={Port + 1}&token={token}";
        using var gen = new QRCodeGenerator();
        using var data = gen.CreateQrCode(payload, QRCodeGenerator.ECCLevel.M);
        using var qr = new PngByteQRCode(data);
        var bytes = qr.GetGraphic(8);
        var bitmap = new BitmapImage();
        using var stream = new InMemoryRandomAccessStream();
        using (var writer = new DataWriter(stream.GetOutputStreamAt(0)))
        {
            writer.WriteBytes(bytes);
            writer.StoreAsync().AsTask().Wait();
        }
        stream.FlushAsync().AsTask().Wait();
        bitmap.SetSourceAsync(stream).AsTask().Wait();
        QrImage.Source = bitmap;
    }

    // ---------- Log ----------

    private void AppendLog(string line)
    {
        _log.Add(line);
        if (_log.Count > 300) _log.RemoveAt(0);
        if (LogList.Items.Count > 0)
            LogList.ScrollIntoView(_log[^1]);
    }

    // ---------- System tray (background companion) ----------

    private IntPtr _trayHwnd;
    private IntPtr _trayWndProc;
    private IntPtr _trayOldProc;
    private bool _trayAdded;

    private void TrayButton_Click(object sender, RoutedEventArgs e) => AppWindow.Hide();

    private void ShowFromTray()
    {
        AppWindow.Show();
        Activate();
        SetForegroundWindow(_trayHwnd);
    }

    private void InitTrayIcon()
    {
        _trayHwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
        if (_trayHwnd == IntPtr.Zero) return;

        // Subclass the window proc to receive tray callback messages.
        _trayProcDelegate = new WndProcDelegate(TrayWndProc);
        _trayWndProc = Marshal.GetFunctionPointerForDelegate(_trayProcDelegate);
        _trayOldProc = SetWindowLongPtr(_trayHwnd, GWLP_WNDPROC, _trayWndProc);

        var data = new NOTIFYICONDATA
        {
            cbSize = (uint)Marshal.SizeOf<NOTIFYICONDATA>(),
            hWnd = _trayHwnd,
            uID = 1,
            uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage = WM_TRAYICON,
            hIcon = LoadIcon(IntPtr.Zero, IDI_APPLICATION),
            szTip = "OpenDeck",
        };
        _trayAdded = Shell_NotifyIcon(NIM_ADD, ref data);
    }

    private void RemoveTrayIcon()
    {
        if (_trayAdded)
        {
            var data = new NOTIFYICONDATA { cbSize = (uint)Marshal.SizeOf<NOTIFYICONDATA>(), hWnd = _trayHwnd, uID = 1 };
            Shell_NotifyIcon(NIM_DELETE, ref data);
            _trayAdded = false;
        }
        if (_trayHwnd != IntPtr.Zero && _trayOldProc != IntPtr.Zero)
            SetWindowLongPtr(_trayHwnd, GWLP_WNDPROC, _trayOldProc);
    }

    // Kept alive for the lifetime of the window — the unmanaged window proc
    // calls into it.
    private WndProcDelegate? _trayProcDelegate;

    private delegate IntPtr WndProcDelegate(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);

    private IntPtr TrayWndProc(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam)
    {
        if (msg == WM_TRAYICON)
        {
            var mouse = (int)(lParam.ToInt64() & 0xFFFF);
            if (mouse is WM_LBUTTONUP or WM_LBUTTONDBLCLK or WM_RBUTTONUP)
                DispatcherQueue.TryEnqueue(ShowFromTray);
            return CallWindowProc(_trayOldProc, hWnd, msg, wParam, lParam);
        }
        return CallWindowProc(_trayOldProc, hWnd, msg, wParam, lParam);
    }

    // ---------- Win32 interop ----------

    private const int WM_TRAYICON = 0x8001; // WM_APP + 1
    private const int WM_LBUTTONUP = 0x0202;
    private const int WM_LBUTTONDBLCLK = 0x0203;
    private const int WM_RBUTTONUP = 0x0205;
    private const int GWLP_WNDPROC = -4;
    private const int NIM_ADD = 0x00000000;
    private const int NIM_DELETE = 0x00000002;
    private const int NIF_MESSAGE = 0x00000001;
    private const int NIF_ICON = 0x00000002;
    private const int NIF_TIP = 0x00000004;
    private static readonly IntPtr IDI_APPLICATION = (IntPtr)32512;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct NOTIFYICONDATA
    {
        public uint cbSize;
        public IntPtr hWnd;
        public uint uID;
        public uint uFlags;
        public uint uCallbackMessage;
        public IntPtr hIcon;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)]
        public string szTip;
        public uint dwState;
        public uint dwStateMask;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)]
        public string szInfo;
        public uint uTimeoutOrVersion;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)]
        public string szInfoTitle;
        public uint dwInfoFlags;
        public Guid guidItem;
        public IntPtr hBalloonIcon;
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern bool Shell_NotifyIcon(int dwMessage, ref NOTIFYICONDATA lpdata);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr LoadIcon(IntPtr hInstance, IntPtr lpIconName);

    [DllImport("user32.dll", EntryPoint = "SetWindowLongPtr")]
    private static extern IntPtr SetWindowLongPtr(IntPtr hWnd, int nIndex, IntPtr dwNewLong);

    [DllImport("user32.dll", EntryPoint = "CallWindowProc")]
    private static extern IntPtr CallWindowProc(IntPtr lpPrevWndFunc, IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);

    [DllImport("user32.dll")]
    private static extern bool SetForegroundWindow(IntPtr hWnd);

    // ---------- Applications (registry uninstall keys + Start Menu shortcuts) ----------

    private async Task LoadAppsAsync()
    {
        var apps = await Task.Run(ScanInstalledApps);
        _allApps = apps;
        DispatcherQueue.TryEnqueue(() =>
        {
            ApplyAppsFilter();
            NoAppsText.Visibility = apps.Count == 0
                ? Visibility.Visible : Visibility.Collapsed;
        });
    }

    private void ApplyAppsFilter()
    {
        var q = AppsFilterBox.Text.Trim();
        _apps.Clear();
        foreach (var a in _allApps.Where(a =>
            q.Length == 0 || a.Name.Contains(q, StringComparison.OrdinalIgnoreCase)))
            _apps.Add(a);
    }

    private void AppsRefresh_Click(object sender, RoutedEventArgs e) => _ = LoadAppsAsync();

    private void AppLaunch_Click(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: AppItem app } && app.LaunchTarget is { } target)
        {
            try
            {
                var psi = new ProcessStartInfo(target)
                {
                    Arguments = app.LaunchArgs ?? "",
                    UseShellExecute = true,
                };
                Process.Start(psi);
            }
            catch (Exception ex) { AppendLog($"launch '{app.Name}' failed: {ex.Message}"); }
        }
    }

    private void AppUninstall_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not FrameworkElement { Tag: AppItem app } ||
            string.IsNullOrEmpty(app.UninstallString)) return;
        var (file, args) = SplitCommandLine(app.UninstallString);
        try
        {
            Process.Start(new ProcessStartInfo(file)
            {
                Arguments = args,
                UseShellExecute = true,
                Verb = "runas",
            });
            AppendLog($"uninstall started: {app.Name}");
        }
        catch (Exception ex) { AppendLog($"uninstall '{app.Name}' failed: {ex.Message}"); }
    }

    private static List<AppItem> ScanInstalledApps()
    {
        var byName = new Dictionary<string, AppItem>(StringComparer.OrdinalIgnoreCase);

        // Start Menu shortcuts → launch targets.
        var startDirs = new[]
        {
            Environment.GetFolderPath(Environment.SpecialFolder.CommonStartMenu) + @"\Programs",
            Environment.GetFolderPath(Environment.SpecialFolder.StartMenu) + @"\Programs",
        };
        foreach (var dir in startDirs)
        {
            if (!Directory.Exists(dir)) continue;
            foreach (var lnk in Directory.EnumerateFiles(dir, "*.lnk", SearchOption.AllDirectories))
            {
                try
                {
                    var name = Path.GetFileNameWithoutExtension(lnk);
                    if (name.Equals("Uninstall", StringComparison.OrdinalIgnoreCase)) continue;
                    var (target, args) = ReadShortcut(lnk);
                    if (target is null) continue;
                    var key = name;
                    if (!byName.TryGetValue(key, out var item))
                    {
                        item = new AppItem { Name = name };
                        byName[key] = item;
                    }
                    item.LaunchTarget = target;
                    item.LaunchArgs = args;
                    if (string.IsNullOrEmpty(item.Subtitle))
                        item.Subtitle = "Start Menu";
                }
                catch { }
            }
        }

        // Registry uninstall entries → version/publisher/uninstall string.
        var roots = new[] { Registry.LocalMachine, Registry.CurrentUser };
        var subkeys = new[]
        {
            @"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*",
            @"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*",
        };
        foreach (var root in roots)
        foreach (var path in subkeys)
        {
            using var baseKey = root.OpenSubKey(path);
            if (baseKey is null) continue;
            foreach (var sub in baseKey.GetSubKeyNames())
            {
                try
                {
                    using var k = baseKey.OpenSubKey(sub);
                    if (k is null) continue;
                    if (k.GetValue("SystemComponent") is int sc && sc == 1) continue;
                    var display = k.GetValue("DisplayName") as string;
                    if (string.IsNullOrWhiteSpace(display)) continue;
                    var publisher = k.GetValue("Publisher") as string ?? "";
                    var version = k.GetValue("DisplayVersion") as string ?? "";
                    var uninstall = (k.GetValue("QuietUninstallString") as string)
                        ?? (k.GetValue("UninstallString") as string);
                    var subtitle = string.Join(" · ",
                        new[] { publisher, version }.Where(s => !string.IsNullOrEmpty(s)));

                    if (byName.TryGetValue(display, out var existing))
                    {
                        existing.UninstallString ??= uninstall;
                        if (string.IsNullOrEmpty(existing.Subtitle) ||
                            existing.Subtitle == "Start Menu")
                            existing.Subtitle = subtitle;
                    }
                    else
                    {
                        byName[display] = new AppItem
                        {
                            Name = display,
                            Subtitle = subtitle,
                            UninstallString = uninstall,
                        };
                    }
                }
                catch { }
            }
        }

        return byName.Values
            .OrderBy(a => a.Name, StringComparer.OrdinalIgnoreCase)
            .ToList();
    }

    /// Reads a .lnk via the WScript.Shell COM object.
    private static (string? Target, string? Args) ReadShortcut(string lnkPath)
    {
        var shellType = Type.GetTypeFromProgID("WScript.Shell");
        if (shellType is null) return (null, null);
        dynamic shell = Activator.CreateInstance(shellType)!;
        dynamic shortcut = shell.CreateShortcut(lnkPath);
        string? target = shortcut.TargetPath;
        string? args = shortcut.Arguments;
        // Skip URL/internet shortcuts and shell-internal targets.
        if (target is null || target.StartsWith("http", StringComparison.OrdinalIgnoreCase))
            return (null, null);
        return (target, args);
    }

    private static (string File, string Args) SplitCommandLine(string cmdline)
    {
        cmdline = cmdline.Trim();
        if (cmdline.StartsWith('"'))
        {
            var end = cmdline.IndexOf('"', 1);
            if (end > 0)
                return (cmdline[1..end], cmdline[(end + 1)..].Trim());
        }
        var space = cmdline.IndexOf(' ');
        return space < 0 ? (cmdline, "") : (cmdline[..space], cmdline[(space + 1)..].Trim());
    }

    // ---------- Packages (winget) ----------

    private async Task InitWingetAsync()
    {
        var ok = await Task.Run(() => RunCapture("winget", "--version") is not null);
        _wingetAvailable = ok;
        DispatcherQueue.TryEnqueue(() =>
        {
            if (!ok)
            {
                PkgStatusText.Text = "winget not found — install 'App Installer' from the Microsoft Store";
                PackagesExpander.IsEnabled = false;
            }
            else
            {
                _ = LoadWingetUpgradesAsync();
            }
        });
    }

    private void PkgRefresh_Click(object sender, RoutedEventArgs e) => _ = LoadWingetUpgradesAsync();

    private void PkgSearch_Click(object sender, RoutedEventArgs e) => _ = SearchWingetAsync();

    private void PkgSearchBox_KeyDown(object sender, Microsoft.UI.Xaml.Input.KeyRoutedEventArgs e)
    {
        if (e.Key == Windows.System.VirtualKey.Enter) _ = SearchWingetAsync();
    }

    private async Task SearchWingetAsync()
    {
        var q = PkgSearchBox.Text.Trim();
        if (q.Length == 0 || !_wingetAvailable) return;
        SetPkgStatus("Searching…");
        var pkgs = await Task.Run(() => ParseWingetSearch(RunCapture("winget",
            $"search --accept-source-agreements \"{q.Replace("\"", "") }\"")));
        DispatcherQueue.TryEnqueue(() =>
        {
            _pkgs.Clear();
            foreach (var p in pkgs) _pkgs.Add(p);
            NoPkgsText.Visibility = pkgs.Count == 0
                ? Visibility.Visible : Visibility.Collapsed;
            SetPkgStatus($"{pkgs.Count} result(s)");
        });
    }

    private async Task LoadWingetUpgradesAsync()
    {
        if (!_wingetAvailable) return;
        SetPkgStatus("Loading upgrades…");
        var upgradable = await Task.Run(() =>
            ParseWingetUpgrades(RunCapture("winget", "upgrade --accept-source-agreements")));
        DispatcherQueue.TryEnqueue(() =>
        {
            _pkgs.Clear();
            foreach (var p in upgradable) _pkgs.Add(p);
            NoPkgsText.Visibility = upgradable.Count == 0
                ? Visibility.Visible : Visibility.Collapsed;
            SetPkgStatus(upgradable.Count == 0
                ? "All packages up to date"
                : $"{upgradable.Count} upgrade(s) available — search to install more");
        });
    }

    private void PkgUpgradeAll_Click(object sender, RoutedEventArgs e)
    {
        if (!_wingetAvailable) return;
        SetPkgStatus("Upgrading all…");
        _ = Task.Run(() =>
        {
            var output = RunCapture("winget",
                "upgrade --all --silent --accept-package-agreements --accept-source-agreements");
            DispatcherQueue.TryEnqueue(() =>
            {
                AppendLog($"winget upgrade --all: {Tail(output, 400)}");
                _ = LoadWingetUpgradesAsync();
            });
        });
    }

    private async void PkgAction_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not FrameworkElement { Tag: PkgItem pkg }) return;
        if (!_wingetAvailable) return;
        var (verb, extra) = pkg.Action switch
        {
            "Upgrade" => ("upgrade", $"--id \"{pkg.Id}\" --exact"),
            "Uninstall" => ("uninstall", $"--id \"{pkg.Id}\" --exact"),
            _ => ("install", $"--id \"{pkg.Id}\" --exact"),
        };
        var args = $"{verb} {extra} --silent --accept-package-agreements --accept-source-agreements";
        SetPkgStatus($"{pkg.Action} {pkg.Name}…");
        var output = await Task.Run(() => RunCapture("winget", args));
        DispatcherQueue.TryEnqueue(() =>
        {
            AppendLog($"winget {verb} {pkg.Id}: {Tail(output, 300)}");
            SetPkgStatus($"{pkg.Action} {pkg.Name} finished");
            _ = LoadWingetUpgradesAsync();
        });
    }

    private void SetPkgStatus(string text) =>
        DispatcherQueue.TryEnqueue(() => PkgStatusText.Text = text);

    private static List<PkgItem> ParseWingetSearch(string? output)
    {
        var list = new List<PkgItem>();
        if (output is null) return list;
        foreach (var line in output.Split('\n'))
        {
            var t = line.Trim();
            if (t.Length == 0 || t.StartsWith('-') || t.StartsWith("Name", StringComparison.OrdinalIgnoreCase)
                || t.Contains("No package", StringComparison.OrdinalIgnoreCase))
                continue;
            var tokens = t.Split(' ', StringSplitOptions.RemoveEmptyEntries);
            if (tokens.Length < 3) continue;
            var version = tokens[^1];
            var id = tokens[^2];
            var name = string.Join(' ', tokens[..^2]);
            if (id.StartsWith('-')) continue;
            list.Add(new PkgItem { Name = name, Id = id, Version = version, Action = "Install" });
        }
        return list;
    }

    private static List<PkgItem> ParseWingetUpgrades(string? output)
    {
        var list = new List<PkgItem>();
        if (output is null) return list;
        foreach (var line in output.Split('\n'))
        {
            var t = line.Trim();
            if (t.Length == 0 || t.StartsWith('-') || t.StartsWith("Name", StringComparison.OrdinalIgnoreCase))
                continue;
            var tokens = t.Split(' ', StringSplitOptions.RemoveEmptyEntries);
            // Columns: Name Id Version Available Source
            if (tokens.Length < 5) continue;
            var source = tokens[^1];
            var available = tokens[^2];
            var version = tokens[^3];
            var id = tokens[^4];
            var name = string.Join(' ', tokens[..^4]);
            if (source.StartsWith('-') || available == "—") continue;
            list.Add(new PkgItem
            {
                Name = name, Id = id, Version = version, Available = available,
                Action = "Upgrade",
            });
        }
        return list;
    }

    // ---------- Services (Service Control Manager via sc.exe) ----------

    private async Task LoadServicesAsync()
    {
        var svcs = await Task.Run(ScanServices);
        _allServices = svcs;
        DispatcherQueue.TryEnqueue(() =>
        {
            ApplySvcFilter();
            NoServicesText.Visibility = svcs.Count == 0
                ? Visibility.Visible : Visibility.Collapsed;
        });
    }

    private void ApplySvcFilter()
    {
        var q = SvcFilterBox.Text.Trim();
        _services.Clear();
        foreach (var s in _allServices.Where(s =>
            q.Length == 0 ||
            s.Name.Contains(q, StringComparison.OrdinalIgnoreCase) ||
            s.State.Contains(q, StringComparison.OrdinalIgnoreCase)))
            _services.Add(s);
    }

    private void SvcRefresh_Click(object sender, RoutedEventArgs e) => _ = LoadServicesAsync();

    private async void SvcStart_Click(object sender, RoutedEventArgs e) =>
        await SvcControlAsync(sender, "start");

    private async void SvcStop_Click(object sender, RoutedEventArgs e) =>
        await SvcControlAsync(sender, "stop");

    private async Task SvcControlAsync(object sender, string verb)
    {
        if (sender is not FrameworkElement { Tag: SvcItem svc }) return;
        var output = await Task.Run(() => RunCapture("net", $"{verb} \"{svc.Name}\""));
        DispatcherQueue.TryEnqueue(() =>
        {
            AppendLog($"net {verb} {svc.Name}: {Tail(output, 200)}");
            _ = LoadServicesAsync();
        });
    }

    private static List<SvcItem> ScanServices()
    {
        var output = RunCapture("sc", "query type= service state= all");
        var list = new List<SvcItem>();
        if (output is null) return list;
        string? name = null;
        foreach (var raw in output.Split('\n'))
        {
            var line = raw.Trim();
            if (line.StartsWith("SERVICE_NAME:", StringComparison.OrdinalIgnoreCase))
            {
                name = line["SERVICE_NAME:".Length..].Trim();
            }
            else if (name is not null && line.StartsWith("STATE:", StringComparison.OrdinalIgnoreCase))
            {
                var state = line["STATE:".Length..].Trim();
                // "4  RUNNING" / "1  STOPPED" — keep the word after the number.
                var word = state.Split(' ', StringSplitOptions.RemoveEmptyEntries)
                    .Skip(1).FirstOrDefault() ?? state;
                if (word.Equals("RUNNING", StringComparison.OrdinalIgnoreCase))
                    list.Add(new SvcItem { Name = name, State = "Running" });
                else if (word.Equals("STOPPED", StringComparison.OrdinalIgnoreCase))
                    list.Add(new SvcItem { Name = name, State = "Stopped" });
                name = null;
            }
        }
        return list.OrderBy(s => s.Name, StringComparer.OrdinalIgnoreCase).ToList();
    }

    // ---------- Process helper ----------

    /// Runs a command, captures stdout, returns null on launch failure.
    private static string? RunCapture(string file, string arguments)
    {
        try
        {
            var psi = new ProcessStartInfo(file, arguments)
            {
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                UseShellExecute = false,
                CreateNoWindow = true,
            };
            using var p = Process.Start(psi);
            if (p is null) return null;
            var stderrTask = p.StandardError.ReadToEndAsync();
            var stdout = p.StandardOutput.ReadToEnd();
            var stderr = stderrTask.GetAwaiter().GetResult();
            p.WaitForExit(120_000);
            var combined = stdout + (stderr.Length > 0 ? "\n" + stderr : "");
            return combined.Trim();
        }
        catch { return null; }
    }

    private static string Tail(string? s, int max) =>
        s is null ? "(no output)" : s.Length <= max ? s : s[^max..];

    // ---------- Helpers ----------

    private static string? ParseToken(string line)
    {
        const string marker = "Pairing token";
        var idx = line.IndexOf(marker, StringComparison.Ordinal);
        if (idx < 0) return null;
        var rest = line[(idx + marker.Length)..].TrimStart(':', ' ');
        var end = rest.IndexOfAny(new[] { ' ', '\t' });
        var token = end < 0 ? rest : rest[..end];
        return string.IsNullOrEmpty(token) ? null : token;
    }

    private static string? FindServerBinary()
    {
        var candidates = new List<string>();
        var env = Environment.GetEnvironmentVariable("OPENSDECK_SERVER");
        if (!string.IsNullOrEmpty(env)) candidates.Add(env);
        candidates.Add(Path.Combine(AppContext.BaseDirectory, "open-deck-server.exe"));
        foreach (var dir in (Environment.GetEnvironmentVariable("PATH") ?? "")
                     .Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries))
            candidates.Add(Path.Combine(dir, "open-deck-server.exe"));
        return candidates.FirstOrDefault(File.Exists);
    }

    private static string LanIp()
    {
        try
        {
            using var socket = new Socket(AddressFamily.InterNetwork, SocketType.Dgram, ProtocolType.Udp);
            socket.Connect("192.0.2.1", 80);
            if (socket.LocalEndPoint is IPEndPoint ep) return ep.Address.ToString();
        }
        catch { }
        return "THIS_PC";
    }
}
