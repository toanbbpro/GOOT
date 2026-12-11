using System.Security.Cryptography;
using Microsoft.Win32;

namespace GOOT.Services;

public sealed class AppSettings
{
    public int WeeklyHour { get; set; } = 22;
    public int WeeklyMinute { get; set; }
    public int[] WeeklyDays { get; set; } = [];
    public bool IsWeeklyActive { get; set; }
    public bool UsePassword { get; set; }
    public string PasswordHash { get; set; } = "";
    public bool IsEnglish { get; set; }
    public PowerAction Action { get; set; } = PowerAction.Shutdown;
}

public static class SettingsService
{
    private const string SettingsKey = @"SOFTWARE\GOOT\Settings";
    private const string RunKey = @"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
    private const string RunName = "GOOT";

    public static AppSettings Load()
    {
        var s = new AppSettings();
        try
        {
            using var k = Registry.CurrentUser.OpenSubKey(SettingsKey);
            if (k == null) return s;

            s.WeeklyHour = Math.Clamp(GetInt(k, "WeeklyHour", s.WeeklyHour), 0, 23);
            s.WeeklyMinute = Math.Clamp(GetInt(k, "WeeklyMinute", 0), 0, 59);
            s.WeeklyDays = (k.GetValue("WeeklyDays") as string ?? "")
                .Split(',', StringSplitOptions.RemoveEmptyEntries)
                .Select(x => int.TryParse(x, out var d) ? d : -1)
                .Where(d => d is >= 0 and <= 6)
                .ToArray();
            s.IsWeeklyActive = GetInt(k, "IsWeeklyActive", 0) != 0;
            s.UsePassword = GetInt(k, "UsePassword", 0) != 0;
            s.PasswordHash = k.GetValue("PasswordHash") as string ?? "";
            s.IsEnglish = GetInt(k, "IsEnglish", 0) != 0;
            var a = GetInt(k, "Action", (int)PowerAction.Shutdown);
            s.Action = Enum.IsDefined(typeof(PowerAction), a) ? (PowerAction)a : PowerAction.Shutdown;
        }
        catch { /* fall back to defaults */ }
        return s;
    }

    public static void Save(AppSettings s)
    {
        using var k = Registry.CurrentUser.CreateSubKey(SettingsKey);
        k.SetValue("WeeklyHour", s.WeeklyHour, RegistryValueKind.DWord);
        k.SetValue("WeeklyMinute", s.WeeklyMinute, RegistryValueKind.DWord);
        k.SetValue("WeeklyDays", string.Join(",", s.WeeklyDays));
        k.SetValue("IsWeeklyActive", s.IsWeeklyActive ? 1 : 0, RegistryValueKind.DWord);
        k.SetValue("UsePassword", s.UsePassword ? 1 : 0, RegistryValueKind.DWord);
        k.SetValue("PasswordHash", s.PasswordHash ?? "");
        k.SetValue("IsEnglish", s.IsEnglish ? 1 : 0, RegistryValueKind.DWord);
        k.SetValue("Action", (int)s.Action, RegistryValueKind.DWord);
        k.DeleteValue("Password", false); // legacy plaintext from v1.3.x
    }

    private static int GetInt(RegistryKey k, string name, int def) =>
        k.GetValue(name) is int i ? i : def;

    // Format: Base64(salt):Base64(SHA256(salt + password))
    public static string HashPassword(string password)
    {
        var salt = RandomNumberGenerator.GetBytes(16);
        return $"{Convert.ToBase64String(salt)}:{Convert.ToBase64String(Hash(salt, password))}";
    }

    public static bool VerifyPassword(string password, string storedHash)
    {
        var parts = (storedHash ?? "").Split(':');
        if (parts.Length != 2) return false;
        try
        {
            var salt = Convert.FromBase64String(parts[0]);
            var expected = Convert.FromBase64String(parts[1]);
            return CryptographicOperations.FixedTimeEquals(Hash(salt, password ?? ""), expected);
        }
        catch (FormatException) { return false; }
    }

    private static byte[] Hash(byte[] salt, string password) =>
        SHA256.HashData([.. salt, .. System.Text.Encoding.UTF8.GetBytes(password)]);

    public static bool IsStartupEnabled()
    {
        using var k = Registry.CurrentUser.OpenSubKey(RunKey);
        return k?.GetValue(RunName) is string v && v.Length > 0;
    }

    public static void SetStartup(bool enable)
    {
        using var k = Registry.CurrentUser.CreateSubKey(RunKey);
        if (enable) k.SetValue(RunName, $"\"{Application.ExecutablePath}\"");
        else k.DeleteValue(RunName, false);
    }
}
