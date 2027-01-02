; MarkReader Windows 安装包（Inno Setup 6）。
;
; 构建（自动从 Cargo.toml 读取版本）：
;   powershell -ExecutionPolicy Bypass -File installer\build.ps1
; 或手动指定版本：
;   ISCC.exe /DMyAppVersion=0.2.0 installer\markreader.iss
; 输出：target\installer\MarkReader-Setup-<版本>.exe
;
; 注意：本文件需保存为 UTF-8 带 BOM（Inno Setup 才能正确解析中文文案）。

#ifndef MyAppVersion
  #define MyAppVersion "0.2.0"
#endif

#define MyAppName "MarkReader"
#define MyAppExeName "markreader.exe"
#define MyAppPublisher "MarkReader"
#define MyAppUrl "https://github.com/xxyloker/MarkReader"

[Setup]
; 固定 AppId：升级安装 / 覆盖安装依赖它，不要修改
AppId={{9B0F4333-5D3E-43D8-92A2-4944569F6A58}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppUrl}
AppSupportURL={#MyAppUrl}
AppUpdatesURL={#MyAppUrl}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
; 默认按当前用户安装（无需管理员），向导里可切换为所有用户
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
; 仅支持 64 位 Windows（程序为 x86_64 构建）
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\target\installer
OutputBaseFilename=MarkReader-Setup-{#MyAppVersion}
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes

[Languages]
Name: "chinesesimplified"; MessagesFile: "ChineseSimplified.isl"

[Tasks]
Name: "startmenuicon"; Description: "创建开始菜单快捷方式（推荐）"; GroupDescription: "快捷方式："
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "快捷方式："; Flags: unchecked

[Files]
Source: "..\target\release\markreader.exe"; DestDir: "{app}"; Flags: ignoreversion
; 快捷方式创建 / 卸载清理脚本（写入 AppUserModelID，与程序内的 AUMID 一致）
Source: "..\assets\install-windows-shortcut.ps1"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
; Inno 的 [Icons] 无法写入 AppUserModelID，开始菜单快捷方式改为调用脚本创建
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\install-windows-shortcut.ps1"" -Exe ""{app}\{#MyAppExeName}"""; Flags: runhidden waituntilterminated; Tasks: startmenuicon
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,MarkReader}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\install-windows-shortcut.ps1"" -Uninstall"; Flags: runhidden waituntilterminated; RunOnceId: "RemoveStartMenuShortcut"
