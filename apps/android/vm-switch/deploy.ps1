# Deploy the phone's VM switch as a Cloud Run function (Google Cloud's documented "start/stop Compute Engine
# instances with Cloud Run functions" pattern). Run once from the repo root:  .\apps\android\vm-switch\deploy.ps1
# Creates: APIs (functions, run, cloudbuild, artifactregistry, secretmanager), service account arcnave-vm-switch with
# a minimal custom IAM role (compute.instances.get/start/stop ONLY) on the ONE instance, secret arcnave-vm-switch-key,
# and function arcnave-vm-switch. Re-running keeps the existing key.
param(
  [string]$Project = "arcnave-train-5959", [string]$Region = "us-central1",
  [string]$Zone = "us-central1-c", [string]$Vm = "arcnave-train-v4",
  [int]$MaxUptimeMinutes = 240
)
# gcloud writes progress to stderr, which Windows PowerShell 5.1 turns into errors under "Stop"; check exit codes instead.
$ErrorActionPreference = "Continue"
function Ok($what) { if ($LASTEXITCODE -ne 0) { throw "$what failed (exit $LASTEXITCODE)" } }

$sa = "arcnave-vm-switch@$Project.iam.gserviceaccount.com"
$roleId = "arcnaveVmSwitchRole"
$roleName = "projects/$Project/roles/$roleId"

gcloud services enable cloudfunctions.googleapis.com run.googleapis.com cloudbuild.googleapis.com `
  artifactregistry.googleapis.com secretmanager.googleapis.com --project $Project
Ok "enable APIs"

if (-not (gcloud iam service-accounts list --project $Project --filter "email=$sa" --format "value(email)")) {
  gcloud iam service-accounts create arcnave-vm-switch --display-name "Arcnave phone VM switch" --project $Project
  Ok "create service account"
}

# SEC-31: least-privilege custom IAM role (get/start/stop only; never roles/compute.instanceAdmin.v1)
$existingRole = gcloud iam roles describe $roleId --project $Project --format "value(name)" 2>$null
if (-not $existingRole) {
  gcloud iam roles create $roleId --project $Project `
    --title "Arcnave VM Switch" `
    --description "Minimal permissions to inspect, start, and stop the Arcnave model VM" `
    --permissions "compute.instances.get,compute.instances.start,compute.instances.stop" `
    --stage GA | Out-Null
  Ok "create custom IAM role"
}

gcloud compute instances add-iam-policy-binding $Vm --zone $Zone --project $Project `
  --member "serviceAccount:$sa" --role $roleName | Out-Null
Ok "bind custom IAM role to VM"

$secret = "arcnave-vm-switch-key"
if (-not (gcloud secrets list --project $Project --filter "name~$secret" --format "value(name)")) {
  $bytes = New-Object byte[] 32; [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
  $key = [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+','-').Replace('/','_')
  # AND-03: pipe secret over stdin instead of writing plaintext to a temp file
  $key | gcloud secrets create $secret --data-file=- --project $Project
  Ok "create secret"
}

gcloud secrets add-iam-policy-binding $secret --member "serviceAccount:$sa" --role roles/secretmanager.secretAccessor --project $Project | Out-Null
Ok "bind secretAccessor"

gcloud functions deploy arcnave-vm-switch --gen2 --runtime python312 --region $Region --project $Project `
  --source "$PSScriptRoot" --entry-point vm_switch --trigger-http --allow-unauthenticated `
  --service-account $sa --memory 256Mi --max-instances 1 `
  --set-env-vars "VM_PROJECT=$Project,VM_ZONE=$Zone,VM_NAME=$Vm,MAX_UPTIME_MINUTES=$MaxUptimeMinutes" `
  --set-secrets "SWITCH_KEY=${secret}:latest"
Ok "deploy Cloud Run function"

$url = gcloud functions describe arcnave-vm-switch --gen2 --region $Region --project $Project --format "value(serviceConfig.uri)"
Ok "describe Cloud Run function"

# Link + key go to a file outside git with restricted NTFS ACLs, not to the console.
$out = Join-Path $env:USERPROFILE ".arcnave\vm_switch.txt"
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
$key = gcloud secrets versions access latest --secret $secret --project $Project
Ok "access secret"
"link: $url`nkey:  $key" | Set-Content -Encoding utf8 $out
icacls $out /inheritance:r /grant:r "${env:USERNAME}:(R,W)" | Out-Null
Write-Host "`nVM switch link: $url"
Write-Host "Link and key saved to $out with user-only permissions (type them into the app: Settings > VM switch)."
