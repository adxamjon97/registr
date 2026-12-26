# `registr http` that starts with Windows: a task of the scheduler. Run in PowerShell as an administrator:
#   .\registr-task.ps1 -Program C:\Registr\registr.exe -Conf C:\Registr\conf -Base C:\ProgramData\Registr\registr.db -User Администратор
# registr.exe is a plain program and not a service of Windows, so `sc create` does not suit it (error 1053); the scheduler starts it and starts it again after a fault.
# Outside it is seen only through a proxy with HTTPS: IIS (URL Rewrite and ARR), Caddy or nginx for Windows.
# At a stop the program is ended at once: what was not finished is rolled back by the base itself.
param(
    [Parameter(Mandatory)][string]$Program,
    [Parameter(Mandatory)][string]$Conf,
    [Parameter(Mandatory)][string]$Base,
    [Parameter(Mandatory)][string]$User,
    [string]$Listen = '127.0.0.1:8080',
    [string]$Name = 'Registr HTTP'
)
$ErrorActionPreference = 'Stop'
foreach ($x in $Program, $Conf) { if (-not (Test-Path -LiteralPath $x)) { throw "Not found: $x" } }
$dir = Join-Path $env:ProgramData 'Registr'
New-Item -ItemType Directory -Force $dir | Out-Null
# the folder is for administrators, the system and the account of the task; the numbers are the same in Windows of any language
icacls $dir /inheritance:r /grant '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' '*S-1-5-19:(OI)(CI)M' | Out-Null
if ($LASTEXITCODE) { throw 'icacls has failed' }
$secret = Join-Path $dir 'password'
$typed = Read-Host -AsSecureString "Password of $User"
[IO.File]::WriteAllText($secret, [Net.NetworkCredential]::new('', $typed).Password)
$run = Join-Path $dir 'run.ps1'
$q = { param($t) "'" + $t.Replace("'", "''") + "'" }
@"
`$env:REGISTR_USER = $(& $q $User)
`$env:REGISTR_PASSWORD_FILE = $(& $q $secret)
`$env:REGISTR_HTTP_PROXY = '127.0.0.1,::1'
& $(& $q $Program) http $(& $q $Conf) $(& $q $Base) $(& $q $Listen) *>> $(& $q (Join-Path $dir 'http.log'))
exit `$LASTEXITCODE
"@ | Set-Content -LiteralPath $run -Encoding utf8
# Windows PowerShell 5 needs the mark at the start of a file with letters that are not Latin
[IO.File]::WriteAllText($run, [IO.File]::ReadAllText($run), [Text.UTF8Encoding]::new($true))
$action = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$run`""
$settings = New-ScheduledTaskSettingsSet -RestartCount 999 -RestartInterval (New-TimeSpan -Minutes 1) -ExecutionTimeLimit ([TimeSpan]::Zero) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances IgnoreNew
$who = New-ScheduledTaskPrincipal -UserId 'NT AUTHORITY\LOCAL SERVICE' -LogonType ServiceAccount
Register-ScheduledTask -TaskName $Name -Action $action -Trigger (New-ScheduledTaskTrigger -AtStartup) -Settings $settings -Principal $who -Force | Out-Null
Start-ScheduledTask -TaskName $Name
"The task '$Name' has been started. Log: $(Join-Path $dir 'http.log'). To remove it: Unregister-ScheduledTask -TaskName '$Name'"
