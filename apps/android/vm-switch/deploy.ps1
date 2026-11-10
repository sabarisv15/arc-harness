# Deploy the phone's VM switch as a Cloud Run function (Google Cloud's documented "start/stop Compute Engine
# instances with Cloud Run functions" pattern). Run once from the repo root:  .\android\vm-switch\deploy.ps1
# Creates: APIs (functions, run, cloudbuild, artifactregistry, secretmanager), service account arcnave-vm-switch with
# compute.instanceAdmin.v1 on the ONE instance only, secret arcnave-vm-switch-key, function arcnave-vm-switch.
# Prints the link and the key to type into the app (Settings). Re-running keeps the existing key.
param(
  [string]$Project = "arcnave-train-5959", [string]$Region = "us-central1",
  [string]$Zone = "us-central1-c", [string]$Vm = "arcnave-train-v4"
)
# gcloud writes progress to stderr, which Windows PowerShell 5.1 turns into errors under "Stop"; check exit codes instead.
$ErrorActionPreference = "Continue"
function Ok($what) { if ($LASTEXITCODE -ne 0) { throw "$what failed (exit $LASTEXITCODE)" } }
$sa = "arcnave-vm-switch@$Project.iam.gserviceaccount.com"
gcloud services enable cloudfunctions.googleapis.com run.googleapis.com cloudbuild.googleapis.com `
  artifactregistry.googleapis.com secretmanager.googleapis.com --project $Project
if (-not (gcloud iam service-accounts list --project $Project --filter "email=$sa" --format "value(email)")) {
  gcloud iam service-accounts create arcnave-vm-switch --display-name "Arcnave phone VM switch" --project $Project
}
gcloud compute instances add-iam-policy-binding $Vm --zone $Zone --project $Project `
  --member "serviceAccount:$sa" --role roles/compute.instanceAdmin.v1 | Out-Null
$secret = "arcnave-vm-switch-key"
if (-not (gcloud secrets list --project $Project --filter "name~$secret" --format "value(name)")) {
  $bytes = New-Object byte[] 32; [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
  $key = [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+','-').Replace('/','_')
  $tmp = New-TemporaryFile; [IO.File]::WriteAllText($tmp, $key)
  gcloud secrets create $secret --data-file $tmp --project $Project; Remove-Item $tmp
}
gcloud secrets add-iam-policy-binding $secret --member "serviceAccount:$sa" --role roles/secretmanager.secretAccessor --project $Project | Out-Null
gcloud functions deploy arcnave-vm-switch --gen2 --runtime python312 --region $Region --project $Project `
  --source "$PSScriptRoot" --entry-point vm_switch --trigger-http --allow-unauthenticated `
  --service-account $sa --memory 256Mi --max-instances 1 `
  --set-env-vars "VM_PROJECT=$Project,VM_ZONE=$Zone,VM_NAME=$Vm" --set-secrets "SWITCH_KEY=${secret}:latest"
$url = gcloud functions describe arcnave-vm-switch --gen2 --region $Region --project $Project --format "value(serviceConfig.uri)"
# Link + key go to a file outside git (like ~/.arcnave/tester_logins.txt), not to the console.
$out = Join-Path $env:USERPROFILE ".arcnave\vm_switch.txt"
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
$key = gcloud secrets versions access latest --secret $secret --project $Project
"link: $url`nkey:  $key" | Set-Content -Encoding utf8 $out
Write-Host "`nVM switch link: $url"
Write-Host "Link and key saved to $out (type them into the app: Settings > VM switch)."
