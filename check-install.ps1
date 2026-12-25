# Shows whether Byte is installed and running (handy after opening Byte.exe).
$exe = Join-Path $env:LOCALAPPDATA 'Programs\Byte\Byte.exe'
$lnk = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Byte.lnk'
$run = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue).Byte
$app = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\BytePet' -ErrorAction SilentlyContinue
$proc = Get-Process Byte -ErrorAction SilentlyContinue
"Installed exe     : $(if (Test-Path $exe) { $exe } else { 'MISSING' })"
"Start menu entry  : $(if (Test-Path $lnk) { 'yes' } else { 'MISSING' })"
"Starts w/ Windows : $(if ($run) { $run } else { 'no' })"
"Settings > Apps   : $(if ($app) { "$($app.DisplayName) v$($app.DisplayVersion)" } else { 'MISSING' })"
if (Test-Path $exe) { $i = Get-Item $exe; "Installed build   : $($i.LastWriteTime)  ($([math]::Round($i.Length / 1MB, 1)) MB)" }
"Running           : $(if ($proc) { 'yes, PID ' + ($proc.Id -join ', ') + ' from ' + $proc[0].Path } else { 'no' })"
$voice = Join-Path $env:LOCALAPPDATA 'Programs\Byte\Byte-voice.exe'
"Voice             : $(if (Test-Path $voice) { "installed ($([math]::Round((Get-Item $voice).Length / 1MB, 1)) MB)" } else { 'not installed' }), $(if (Get-Process Byte-voice -ErrorAction SilentlyContinue) { 'ready to talk' } else { 'resting' })"
