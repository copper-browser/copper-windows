<#
Bitwarden passkeys, end to end, on a logged-on Windows desktop (the EC2 test
box's `win.sh run`, whose prelude gives lab-* and cw-* helpers; see the
cw-tools ec2win README). Uploaded beside it in C:\Users\Public\lab:

  copper-pk.exe   the copper.exe under test
  pk-bundle.zip   bw-mock/ (copper-linux crates/copper-creds/tests/fixtures/bw-mock),
                  mock/state.json + site/ (copper-linux
                  crates/copper-app/src/forms/e2e/passkeys_state.py <bw> <state> <site> 8799,
                  then logged_in true and sessions ["e2e-session-not-a-secret"]),
                  site/passkeys.html (copper-linux crates/copper-app/src/forms/e2e)
  py-embed.zip    the Python embeddable zip (the mock and the page's server)

Checks: Copper's authenticator on the page with WebView2's statics kept; the
vault passkey signs in after the check (Windows Hello, else Copper's question),
the signature verifies with WebCrypto, counter 5 -> 6 written back; Cancel is
a bare NotAllowedError; a new passkey is saved to Bitwarden; the chooser picks
it and it signs in; a request with no vault passkey reaches WebView2's own
WebAuthn (the Windows Security dialog, in pk-05-webview2-webauthn.png); off,
nothing is injected. Results in C:\Users\Public\lab\out\pk\result.txt.
#>
param([string]$Exe = 'C:\Users\Public\lab\copper-pk.exe')
# Bitwarden passkeys on Windows, end to end (run in the logged-on desktop by win.sh run):
# a bw mock (Python, embedded) seeded with one synthetic P-256 passkey for localhost, the
# passkeys relying party on http://localhost:8799 (checks every answer with WebCrypto),
# Copper with bitwarden.passkeys on; the agent tools drive the page, keys answer the sheet.
$ErrorActionPreference = 'Continue'
$Lab = 'C:\Users\Public\lab'
$W = "$Lab\pk"
$Out = "$Lab\out\pk"
Remove-Item -Recurse -Force $W, $Out -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $W, $Out | Out-Null
Expand-Archive -Force "$Lab\pk-bundle.zip" $W
Expand-Archive -Force "$Lab\py-embed.zip" "$W\py"
$log = "$Out\result.txt"
function say($s) { Add-Content -Path $log -Value $s; Write-Output $s }
function check($name, $ok, $detail) { say ("{0} {1} - {2}" -f ($(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $detail)) }

# The relying party.
$env:PATH = "$W\py;$env:PATH"
$http = Start-Process "$W\py\python.exe" -ArgumentList @('-m', 'http.server', '8799', '--bind', '127.0.0.1', '--directory', "$W\site") -PassThru -WindowStyle Hidden
Start-Sleep 2
try { $r = Invoke-WebRequest -UseBasicParsing 'http://127.0.0.1:8799/pk.json'; check 'rp: served' ($r.StatusCode -eq 200) '' } catch { check 'rp: served' $false "$_" }

# Copper's world: the switch on, Bitwarden's session kept (the mock knows it).
$world = 'pk-e2e'
$root = Join-Path $env:LOCALAPPDATA "Copper-$world"
Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$root\Data\bitwarden" | Out-Null
$utf8 = New-Object Text.UTF8Encoding $false
[IO.File]::WriteAllText("$root\Data\settings.json", '{"bitwarden.passkeys": true}', $utf8)
[IO.File]::WriteAllText("$root\Data\bitwarden\session", 'e2e-session-not-a-secret', $utf8)
$env:COPPER_BW_PATH = "$W\bw-mock\bw.cmd"
$env:BW_MOCK_STATE = "$W\mock\state.json"
$env:RUST_LOG = 'copper_shell_core=info'
$p = cw-start $Exe $world 47911 -argv @('http://localhost:8799/passkeys.html')
Start-Sleep 6
$p.Refresh()
$hwnd = (Get-Process -Id $p.Id).MainWindowHandle
say "copper pid $($p.Id) hwnd $hwnd"
function ev([string]$fn) {
  $a = @{ function = $fn } | ConvertTo-Json -Compress
  $r = cw-exec $Exe @('--json', 'call', 'browser_evaluate', $a) 60
  return $r.Out
}
function result([string]$kind, [int]$sec = 25) {
  $deadline = (Get-Date).AddSeconds($sec)
  while ((Get-Date) -lt $deadline) {
    $o = ev "() => JSON.stringify(window.__results && window.__results['$kind'] || null)"
    if ($o -match '\\?"ok\\?":') { return $o }
    Start-Sleep -Milliseconds 700
  }
  return $o
}
function shift-tab { [LabUser]::keybd_event(0x10,0,0,[UIntPtr]::Zero); lab-key 0x09; [LabUser]::keybd_event(0x10,0,2,[UIntPtr]::Zero); Start-Sleep -Milliseconds 250 }
# The sheet: [allow] [Cancel], focus on Cancel. Allow = Shift+Tab, Enter; refuse = Escape.
function answer-sheet([string]$name, [switch]$Allow) {
  Start-Sleep 3
  lab-shot "$Out\$name.png"
  lab-front $hwnd | Out-Null
  Start-Sleep -Milliseconds 400
  if ($Allow) { shift-tab; lab-key 0x0D } else { lab-key 0x1B }
  Start-Sleep -Milliseconds 300
}

$o = ev "() => JSON.stringify([typeof window.PublicKeyCredential, !!window.__copperPasskeys, typeof PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable])"
check 'on: Copper''s authenticator is on the page, WebView2''s statics kept' ($o -match 'function' -and $o -match 'true') $o

# 1. The vault passkey (the site lists it): Windows Hello if set up, else Copper's question
#    (focus starts on Cancel: Tab to Sign In, Enter).
ev "() => window.__start('signin')" | Out-Null
answer-sheet 'pk-01-ask' -Allow
$o = result 'signin'
check 'sign-in: answered with the vault passkey, signature verifies (WebCrypto)' ($o -match '\\?"verified\\?":true' -and $o -match '\\?"vault\\?":true') $o
check 'sign-in: counter 5 signed as 6, flags UP|UV|BE|BS' ($o -match '\\?"counter\\?":6' -and $o -match '\\?"flags\\?":29') ''
$st = Get-Content -Raw $env:BW_MOCK_STATE | ConvertFrom-Json
$c = ($st.items | Where-Object { $_.id -eq 'i-passkey' }).login.fido2Credentials[0].counter
check 'sign-in: counter written back to the vault' ($c -eq '6') "vault counter $c"

# 2. Cancel: a bare NotAllowedError (Escape refuses).
ev "() => window.__start('signin')" | Out-Null
answer-sheet 'pk-02-cancel'
$o = result 'signin'
check 'cancel: bare NotAllowedError' ($o -match 'NotAllowedError') $o

# 3. A new passkey, saved to Bitwarden.
ev "() => window.__start('create')" | Out-Null
answer-sheet 'pk-03-save' -Allow
$o = result 'create'
check 'create: saved to Bitwarden, attested ES256' ($o -match '\\?"ok\\?":true' -and $o -match '\\?"algorithm\\?":-7' -and $o -match '\\?"flags\\?":93') $o
$st = Get-Content -Raw $env:BW_MOCK_STATE | ConvertFrom-Json
$new = $st.items | Where-Object { $_.login.username -eq 'newbie' }
check 'create: the vault holds it' ($null -ne $new) ''

# 4. Discoverable: the chooser (ann, newbie, Use Another Passkey, Cancel; focus on Cancel):
#    Shift+Tab twice reaches "newbie"? Use the mouse instead: take the shot, click by layout.
ev "() => window.__start('discoverable')" | Out-Null
Start-Sleep 3
lab-shot "$Out\pk-04-chooser.png"
say 'chooser: shot taken (pk-04-chooser.png); answering with keys Shift+Tab x2, Enter'
lab-front $hwnd | Out-Null
Start-Sleep -Milliseconds 300
shift-tab; shift-tab
lab-shot "$Out\pk-04a-focus.png"
lab-key 0x0D
Start-Sleep 2
lab-shot "$Out\pk-04b-after-chooser.png"
$o = result 'discoverable'
check 'chooser: the new passkey signs in and verifies' ($o -match '\\?"verified\\?":true' -and $o -match '\\?"vault\\?":false') $o

# 5. No vault passkey for the request: WebView2's own WebAuthn takes it (Windows' dialog).
ev "() => { delete window.__results.other; navigator.credentials.get({publicKey:{challenge:new Uint8Array(32), rpId:'localhost', allowCredentials:[{type:'public-key', id:new Uint8Array([9,9,9,9])}], timeout:8000}}).then(r => window.__results.other={ok:true}, e => window.__results.other={ok:false,name:e.name,message:String(e.message)}); return true; }" | Out-Null
Start-Sleep 4
lab-shot "$Out\pk-05-webview2-webauthn.png"
$procs = Get-Process | Where-Object { $_.MainWindowTitle -match 'Windows Security|Security key|Passkey' } | ForEach-Object { "$($_.ProcessName): $($_.MainWindowTitle)" }
say "windows dialogs: $($procs -join '; ')"
$o = result 'other' 30
say "non-vault request answer: $o"

# 6. Off: the next load has nothing of Copper's.
cw-stop $p
[IO.File]::WriteAllText("$root\Data\settings.json", '{"bitwarden.passkeys": false}', $utf8)
$p = cw-start $Exe $world 47911 -argv @('http://localhost:8799/passkeys.html')
Start-Sleep 6
$o = ev "() => JSON.stringify([typeof window.PublicKeyCredential, !!window.__copperPasskeys])"
check 'off: nothing of Copper''s injected' ($o -match 'false') $o
cw-stop $p
Stop-Process -Id $http.Id -Force -ErrorAction SilentlyContinue
Get-ChildItem "$root\Data" -Recurse -Filter *.log -ErrorAction SilentlyContinue | ForEach-Object { Copy-Item $_.FullName "$Out\$($_.Name)" }
Copy-Item $env:BW_MOCK_STATE "$Out\state-after.json"
Copy-Item "$W\mock\calls.log" "$Out\calls.log" -ErrorAction SilentlyContinue
say 'done'
