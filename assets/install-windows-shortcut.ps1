# 把 MarkReader 装进当前用户的「开始」菜单：创建带应用图标与 AppUserModelID 的快捷方式。
#
# 用法（在仓库根目录）：
#   powershell -ExecutionPolicy Bypass -File assets\install-windows-shortcut.ps1
#   powershell -ExecutionPolicy Bypass -File assets\install-windows-shortcut.ps1 -Exe D:\path\markreader.exe
#   powershell -ExecutionPolicy Bypass -File assets\install-windows-shortcut.ps1 -Uninstall
#
# AppUserModelID 必须与程序内 `set_app_identity` 的值一致（src/main.rs），
# 否则把快捷方式固定到任务栏后会出现两个图标。
param(
    [string]$Exe = (Join-Path $PSScriptRoot "..\target\release\markreader.exe"),
    [switch]$Uninstall
)

$AppId = "com.xxyloker.markreader"
$LnkDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$Lnk = Join-Path $LnkDir "MarkReader.lnk"

if ($Uninstall) {
    if (Test-Path $Lnk) { Remove-Item $Lnk; Write-Output "removed $Lnk" } else { Write-Output "not installed" }
    exit 0
}

$Exe = [System.IO.Path]::GetFullPath($Exe)
if (-not (Test-Path $Exe)) {
    Write-Error "找不到可执行文件：$Exe（先 cargo build --release，或用 -Exe 指定路径）"
    exit 1
}

$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($Lnk)
$shortcut.TargetPath = $Exe
$shortcut.WorkingDirectory = Split-Path $Exe
$shortcut.IconLocation = "$Exe,0"
$shortcut.Description = "MarkReader"
$shortcut.Save()

# WScript.Shell 写不了 AppUserModelID，需要 IPropertyStore。
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

[ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IPropertyStore {
    void GetCount(out uint cProps);
    void GetAt(uint iProp, out PROPERTYKEY pkey);
    void GetValue(ref PROPERTYKEY key, out PROPVARIANT pv);
    void SetValue(ref PROPERTYKEY key, ref PROPVARIANT pv);
    void Commit();
}

[StructLayout(LayoutKind.Sequential, Pack = 4)]
public struct PROPERTYKEY {
    public Guid fmtid;
    public uint pid;
}

[StructLayout(LayoutKind.Sequential, Pack = 4)]
public struct PROPVARIANT {
    public ushort vt;
    public ushort reserved1;
    public ushort reserved2;
    public ushort reserved3;
    public IntPtr value;
    public IntPtr value2;
}

public static class ShortcutAppId {
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    static extern int SHGetPropertyStoreFromParsingName(
        string path, IntPtr pbc, uint flags, ref Guid riid,
        [MarshalAs(UnmanagedType.Interface)] out IPropertyStore store);

    public static void Set(string lnkPath, string appId) {
        var iid = new Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99");
        IPropertyStore store;
        int hr = SHGetPropertyStoreFromParsingName(lnkPath, IntPtr.Zero, 2, ref iid, out store);
        if (hr != 0) throw new COMException("SHGetPropertyStoreFromParsingName failed", hr);
        var key = new PROPERTYKEY { fmtid = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"), pid = 5 };
        var pv = new PROPVARIANT { vt = 31, value = Marshal.StringToCoTaskMemUni(appId) };
        try {
            store.SetValue(ref key, ref pv);
            store.Commit();
        } finally {
            Marshal.FreeCoTaskMem(pv.value);
        }
    }
}
"@

[ShortcutAppId]::Set($Lnk, $AppId)
Write-Output "已创建快捷方式：$Lnk"
Write-Output "AppUserModelID = $AppId，图标取自 $Exe"
