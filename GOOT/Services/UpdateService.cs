using System.Diagnostics;
using System.Net.Http;
using System.Text.Json;

namespace GOOT.Services;

public sealed record UpdateInfo(string Version, string DownloadUrl, string ReleaseUrl);

public static class UpdateService
{
    private const string LatestApi = "https://api.github.com/repos/toanbbpro/GOOT/releases/latest";
    private const string FallbackUrl = "https://github.com/toanbbpro/GOOT/releases/latest/download/GOOT.exe";

    private static readonly HttpClient Http = CreateClient();

    private static HttpClient CreateClient()
    {
        var c = new HttpClient { Timeout = TimeSpan.FromSeconds(10) };
        c.DefaultRequestHeaders.UserAgent.ParseAdd("GOOT-Updater");
        return c;
    }

    public static async Task<UpdateInfo?> CheckForUpdateAsync(string currentVersion, CancellationToken ct = default)
    {
        try
        {
            var json = await Http.GetStringAsync(LatestApi, ct);
            using var doc = JsonDocument.Parse(json);
            var root = doc.RootElement;

            var tag = (root.GetProperty("tag_name").GetString() ?? "").Trim().TrimStart('v', 'V');
            if (!Version.TryParse(tag, out var remote) || !Version.TryParse(currentVersion.Trim().TrimStart('v', 'V'), out var current))
                return null;
            if (Normalize(remote) <= Normalize(current)) return null;

            var releaseUrl = root.TryGetProperty("html_url", out var h) ? h.GetString() ?? "" : "";
            var download = FallbackUrl;
            if (root.TryGetProperty("assets", out var assets))
            {
                foreach (var a in assets.EnumerateArray())
                {
                    if (a.GetProperty("name").GetString() == "GOOT.exe")
                    {
                        download = a.GetProperty("browser_download_url").GetString() ?? FallbackUrl;
                        break;
                    }
                }
            }
            return new UpdateInfo(tag, download, releaseUrl);
        }
        catch
        {
            return null;
        }
    }

    public static async Task<bool> DownloadAndApplyAsync(string downloadUrl, CancellationToken ct = default)
    {
        var tmp = Path.Combine(Path.GetTempPath(), $"GOOT_update_{Guid.NewGuid():N}.exe");
        try
        {
            using (var resp = await Http.GetAsync(downloadUrl, HttpCompletionOption.ResponseHeadersRead, ct))
            {
                resp.EnsureSuccessStatusCode();
                await using var fs = File.Create(tmp);
                await resp.Content.CopyToAsync(fs, ct);
            }
            if (new FileInfo(tmp).Length == 0) throw new IOException("Empty download");

            var exe = Environment.ProcessPath ?? Application.ExecutablePath;
            var cmd = $"Wait-Process -Id {Environment.ProcessId} -ErrorAction SilentlyContinue; " +
                      $"Move-Item -Force '{Esc(tmp)}' '{Esc(exe)}'; Start-Process '{Esc(exe)}'";
            var psi = new ProcessStartInfo("powershell.exe")
            {
                UseShellExecute = false,
                CreateNoWindow = true
            };
            foreach (var a in new[] { "-NoProfile", "-WindowStyle", "Hidden", "-Command", cmd })
                psi.ArgumentList.Add(a);
            Process.Start(psi);
            return true;
        }
        catch
        {
            try { File.Delete(tmp); } catch { }
            return false;
        }
    }

    private static string Esc(string s) => s.Replace("'", "''");

    // Unset components are -1; treat them as 0 so 1.4.1 == 1.4.1.0.
    private static Version Normalize(Version v) =>
        new(v.Major, v.Minor, Math.Max(v.Build, 0), Math.Max(v.Revision, 0));
}
