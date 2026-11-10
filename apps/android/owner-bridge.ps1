# Runs android/owner-bridge.sh on the model VM. Piping a file into gcloud.ps1 does not reach the remote bash on
# Windows PowerShell 5.1 (seen 2026-11-07: "bash: line 1: y: command not found"), so the script goes inside the
# command as base64 instead.   Run from the repo root:  .\android\owner-bridge.ps1
$sh = [IO.File]::ReadAllText("$PSScriptRoot\owner-bridge.sh").Replace("`r", "")
$b64 = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($sh))
gcloud compute ssh arcnave-train-v4 --zone us-central1-c --project arcnave-train-5959 --tunnel-through-iap `
  --command "echo $b64 | base64 -d | bash"
