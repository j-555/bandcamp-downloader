$ErrorActionPreference = 'Stop'
$bins = 'examples/empty', 'examples/manual', 'examples/component'
# rotate the first launch so shared driver startup cannot consistently favour one probe
foreach ($round in 0..2) {
    Start-Sleep -Seconds 10
    foreach ($step in 0..2) {
        $bin = $bins[($step + $round) % 3]
        $sample = & "$PSScriptRoot/measure.ps1" "$PSScriptRoot/target/release/$bin.exe" 1
        $sample.run = $round + 1
        $sample
    }
}
