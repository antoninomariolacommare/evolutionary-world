# Saecula development preview for Windows x64

Extract the ZIP to a writable folder and open PowerShell there. The archive runtime and observer run locally. The package includes Electron, the native executables and the required renderer assets. Run the following to create a named archive in your Windows profile and open the observer.

```powershell
$archives = Join-Path $env:LOCALAPPDATA 'Saecula\worlds'
New-Item -ItemType Directory -Path $archives -Force | Out-Null
$world = Join-Path $archives 'First World'
$bytes = New-Object byte[] 32
$rng = [Security.Cryptography.RandomNumberGenerator]::Create()
$rng.GetBytes($bytes)
$rng.Dispose()
$env:SAECULA_ARCHIVE_TOKEN = [BitConverter]::ToString($bytes).Replace('-', '').ToLowerInvariant()
$env:SAECULA_ARCHIVE_PORT = '18700'
Start-Process -FilePath '.\resources\bin\simulation-rs.exe' `
  -ArgumentList '--archive', 'create', ('"{0}"' -f $world), '42' -WindowStyle Hidden
Start-Process -FilePath '.\Saecula.exe'
```

Choose a new folder name for a new world. To reopen a compatible world, use `resume` in place of `create` and omit the seed. To browse a concluded world, use `observe` in place of `create` and omit the seed. Start one native process per port and use the same terminal for both commands. The observer retains its configuration under `%APPDATA%\Saecula`.

Closing the observer leaves the simulation running. **Suspend world** writes a checkpoint and releases the writer. To checkpoint and stop the process, run this from the same terminal.

```powershell
Invoke-RestMethod "http://127.0.0.1:$env:SAECULA_ARCHIVE_PORT/saecula/v1/stop" `
  -Method Post -Headers @{ Authorization = "Bearer $env:SAECULA_ARCHIVE_TOKEN" }
```

The preview displays the live map, census, recorded genealogy, vital events and available social events. Creating and reopening a world currently uses PowerShell. Keep a copy of the exact native executable alongside any world you intend to resume after changing builds.
