; Skript Drive — script Inno Setup
; Compilé par la CI : ISCC /DAppVersion=x.y.z installer\setup.iss

#define AppName      "Skript Drive"
#define AppPublisher "Skript Apps"
#define AppExe       "skript-drive.exe"
#define AppURL       "https://skript-apps.vercel.app"
#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\target\x86_64-pc-windows-msvc\release\skript-drive.exe"
#endif

[Setup]
AppId={{B7C1A0E4-5D2F-4E8B-9A36-7F1D2C84E5A1}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}
DefaultDirName={autopf}\Skript Apps\Skript Drive
DefaultGroupName=Skript Apps
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
SetupIconFile=..\assets\app.ico
OutputDir=..\dist
OutputBaseFilename=skript-drive-setup
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ChangesAssociations=no

[Languages]
Name: "french";  MessagesFile: "compiler:Languages\French.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "contextmenu"; Description: "Ajouter « Ouvrir avec Skript Drive » au menu contextuel des dossiers"; GroupDescription: "Intégration Windows :"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "{#AppExe}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Skript Apps\Skript Drive"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\Skript Drive"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
; Clic droit sur un dossier
Root: HKA; Subkey: "Software\Classes\Directory\shell\SkriptDrive"; ValueType: string; ValueName: ""; ValueData: "Ouvrir avec Skript Drive"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\shell\SkriptDrive"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExe}"""; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\shell\SkriptDrive\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""; Tasks: contextmenu
; Clic droit sur le fond d'un dossier
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\SkriptDrive"; ValueType: string; ValueName: ""; ValueData: "Ouvrir avec Skript Drive"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\SkriptDrive"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExe}"""; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\SkriptDrive\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%V"""; Tasks: contextmenu
; Clic droit sur un lecteur
Root: HKA; Subkey: "Software\Classes\Drive\shell\SkriptDrive"; ValueType: string; ValueName: ""; ValueData: "Ouvrir avec Skript Drive"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Drive\shell\SkriptDrive"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExe}"""; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Drive\shell\SkriptDrive\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""; Tasks: contextmenu

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
