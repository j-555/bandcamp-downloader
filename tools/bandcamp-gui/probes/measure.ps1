param([Parameter(Mandatory)] [string] $Exe, [int] $Runs = 3)
$ErrorActionPreference = 'Stop'
$path = (Resolve-Path -LiteralPath $Exe).Path
for ($i = 1; $i -le $Runs; $i++) {
    $p = Start-Process -FilePath $path -PassThru
    try {
        Start-Sleep -Seconds 6
        $p.Refresh()
        if ($p.HasExited) { throw "exited with $($p.ExitCode)" }
        if (!$p.MainWindowHandle -or !$p.Responding) { throw 'no responsive window' }
        [pscustomobject]@{
            name = $p.ProcessName
            run = $i
            working_set = $p.WorkingSet64
            private_bytes = $p.PrivateMemorySize64
        }
    } finally {
        if (!$p.HasExited) {
            if (!$p.CloseMainWindow() -or !$p.WaitForExit(5000)) {
                $p.Kill()
                throw 'window failed to close'
            }
        }
        $p.Dispose()
    }
}
