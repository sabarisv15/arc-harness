# Arcnave phone app (Android)

Android app for the owner: the Arcnave chat on the VM (the same web UI as the Windows app) and the model VM switch for when
the laptop is not around. The first version (2026-11-07 morning) was a native Compose chat; it lacked pictures,
animations and attachments, so it was replaced by the shared web UI the same day.

- `app/`: the Android project. Since 2026-11-07 (owner: pictures, animations and attachments must match the Windows app) the chat is the **same web UI as the Windows app** (repo `web/`, copied into the APK at build time by the `copyWeb` Gradle task) in a WebView. It is served on the server's own origin with Android's `WebViewAssetLoader` (custom domain); only `/api/...` goes to the VM bridge, as `desktop/serve.cjs` does. `window.arcnaveDesktop` (platform `android`, VM switch only) comes from a document-start script and a `WebMessageListener` limited to that origin, so sandboxed picture iframes cannot reach the VM switch. File picker (attachments), downloads (DownloadManager with the session cookie) and outside links (phone browser) are native. When the server does not answer at launch, a native gate screen shows the VM card. `web/harness/js/desktop.js` keeps folders, the title bar and "Disconnect" off on Android.
- `vm-switch/`: Cloud Run function (Google's documented "start/stop Compute Engine instances with Cloud Run
  functions" pattern) with `status|start|stop` for `arcnave-train-v4` only, guarded by a key header. `deploy.ps1`
  creates it and writes the link + key to `%USERPROFILE%\.arcnave\vm_switch.txt` (not in git). Type both into the app:
  Settings > VM switch. Stop asks first in the app (the VM is shared).

## Build (toolchain on D:, installed 2026-11-07)
```powershell
$env:JAVA_HOME='D:\jdk17'; $env:ANDROID_HOME='D:\android-sdk'
cd android\app; .\gradlew.bat assembleDebug          # -> app\build\outputs\apk\debug\app-debug.apk
D:\android-sdk\platform-tools\adb.exe install -r app\build\outputs\apk\debug\app-debug.apk
```
Phone missing from `adb devices` while Windows lists its "ADB Interface": restart adb (`adb kill-server; adb start-server`); seen 2026-11-07 with the V2503. Each restart makes the V2503 ask "Allow USB debugging?" again unless "Always allow from this computer" is ticked. Screenshots: `adb exec-out screencap` gave half-black images on the V2503; `screencap -p /data/local/tmp/x.png` + `adb pull` works (in Git Bash set `MSYS_NO_PATHCONV=1`).
Test device: emulator `arc35` (Pixel 7, Android 15): `D:\android-sdk\emulator\emulator.exe -avd arc35`.

## Not done yet
- VM switch deployed 2026-11-07 13:27 by the owner: `https://arcnave-vm-switch-x2ubq4p7da-uc.a.run.app` (wrong key 401, GET 405, status OK). The link is built into the app; the key goes to the phone with `.\android\set-switch-key.ps1` (USB, adb-only receiver guarded by `android.permission.DUMP`). Start/stop from the app not yet tried.
- Owner login: `.\android\owner-bridge.ps1` added `arc-bridge0` (:8910, owner / arcnave-test, data `bridge-data/owner`) and Caddy host `owner.136-65-120-219.sslip.io` (2026-11-07 13:44; health, login 200, empty chat list checked). It is the app's default server; testers keep t1-t3.
- Web UI in the app: sign-in page renders on the phone (V2503) and the emulator; viewport units fixed (the WebView needs MATCH_PARENT, else vh = 0). Chat, pictures, attachments and the in-page VM button not yet tested on the phone.
- Debug-key signed (sideload only).
