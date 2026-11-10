# Hands the VM switch link + key (from %USERPROFILE%\.arcnave\vm_switch.txt, written by vm-switch\deploy.ps1) to the
# Arcnave phone app over USB, then restarts the app. Phone plugged in with USB debugging on.
# Run from the repo root:  .\android\set-switch-key.ps1
$adb = "D:\android-sdk\platform-tools\adb.exe"
$f = Join-Path $env:USERPROFILE ".arcnave\vm_switch.txt"
$lines = Get-Content $f
$url = (($lines | Select-String '^link:').Line -replace '^link:\s*', '').Trim()
$key = (($lines | Select-String '^key:').Line -replace '^key:\s*', '').Trim()
$phone = (& $adb devices | Select-String '^\S+\s+device$' | ForEach-Object { ($_ -split '\s+')[0] } | Where-Object { $_ -notlike 'emulator-*' } | Select-Object -First 1)
if (-not $phone) { throw "No phone found (adb devices). Plug it in and allow USB debugging." }
$r = & $adb -s $phone shell am broadcast -a com.arcnave.phone.SET_SWITCH -n com.arcnave.phone/.SwitchKeyReceiver --es key $key --es url $url
if (($r -join ' ') -notmatch 'data="ok"') { throw "The app did not take the key: $($r -join ' ')" }
& $adb -s $phone shell am start -S -n com.arcnave.phone/.MainActivity | Out-Null
Write-Host "VM switch set on $phone. Open Arcnave: the VM card now has Turn on / Turn off."
