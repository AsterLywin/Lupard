using System;
using System.IO;

namespace Lupard.App.Services;

/// <summary>
/// Resolves a .lnk target through the Windows Script Host COM object that
/// ships with Windows. No extra runtime or package is required.
/// </summary>
public static class ShortcutTargetResolver
{
    public static string? Resolve(string shortcutPath)
    {
        object? shell = null;
        object? shortcut = null;
        try
        {
            Type? shellType = Type.GetTypeFromProgID("WScript.Shell");
            if (shellType is null)
            {
                return null;
            }

            shell = Activator.CreateInstance(shellType);
            shortcut = shellType.InvokeMember(
                "CreateShortcut",
                System.Reflection.BindingFlags.InvokeMethod,
                null,
                shell,
                new object[] { shortcutPath });
            object? target = shortcut?.GetType().InvokeMember(
                "TargetPath",
                System.Reflection.BindingFlags.GetProperty,
                null,
                shortcut,
                null);
            string? path = target as string;
            return !string.IsNullOrWhiteSpace(path) &&
                   path!.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) &&
                   File.Exists(path)
                ? path
                : null;
        }
        catch
        {
            return null;
        }
        finally
        {
            Release(shortcut);
            Release(shell);
        }
    }

    private static void Release(object? value)
    {
        if (value is not null && System.Runtime.InteropServices.Marshal.IsComObject(value))
        {
            System.Runtime.InteropServices.Marshal.ReleaseComObject(value);
        }
    }
}
