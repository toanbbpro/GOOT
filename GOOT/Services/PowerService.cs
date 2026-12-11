using System.Diagnostics;
using System.Runtime.InteropServices;

namespace GOOT.Services;

public enum PowerAction { Shutdown, Restart, Sleep, Hibernate, Lock, LogOff }

public static class PowerService
{
    [DllImport("PowrProf.dll", SetLastError = true)]
    private static extern bool SetSuspendState(bool hibernate, bool forceCritical, bool disableWakeEvent);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool LockWorkStation();

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool ExitWindowsEx(uint flags, uint reason);

    public static void Execute(PowerAction action)
    {
        switch (action)
        {
            case PowerAction.Shutdown: RunShutdown("/s"); break;
            case PowerAction.Restart: RunShutdown("/r"); break;
            case PowerAction.Sleep: SetSuspendState(false, false, false); break;
            case PowerAction.Hibernate: SetSuspendState(true, false, false); break;
            case PowerAction.Lock: LockWorkStation(); break;
            case PowerAction.LogOff: ExitWindowsEx(0, 0); break;
        }
    }

    private static void RunShutdown(string mode) =>
        Process.Start(new ProcessStartInfo("shutdown", $"{mode} /f /t 0")
        {
            CreateNoWindow = true,
            UseShellExecute = false
        });
}
