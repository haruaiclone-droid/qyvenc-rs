param(
    [int]$Runs = 7
)

$ErrorActionPreference = "Stop"

if ($Runs -lt 1) {
    throw "Runs must be at least 1"
}

$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
$OutDir = Join-Path (Join-Path $Root "target") "benchmarks"
$Kernel = Join-Path (Join-Path (Join-Path $Root "benchmarks") "kernels") "scalar_loop.qyv"
$Baseline = Join-Path (Join-Path (Join-Path $Root "benchmarks") "baselines") "scalar_loop.c"

function Get-QyvencPath {
    $exe = Join-Path $Root "target\release\qyvenc.exe"
    if (Test-Path $exe) {
        return $exe
    }

    $bin = Join-Path $Root "target\release\qyvenc"
    if (Test-Path $bin) {
        return $bin
    }

    throw "qyvenc release binary was not found"
}

function Invoke-CheckedNative {
    param(
        [string]$Label,
        [string]$Exe,
        [int]$Runs
    )

    $times = @()
    $exitCodes = @()
    for ($i = 0; $i -lt $Runs; $i++) {
        $sw = [Diagnostics.Stopwatch]::StartNew()
        & $Exe | Out-Null
        $code = $LASTEXITCODE
        $sw.Stop()

        $times += $sw.Elapsed.TotalMilliseconds
        $exitCodes += $code
    }

    $expected = $exitCodes[0]
    foreach ($code in $exitCodes) {
        if ($code -ne $expected) {
            throw "$Label produced inconsistent exit codes"
        }
    }

    $sorted = $times | Sort-Object
    $median = $sorted[[int]($sorted.Count / 2)]
    [pscustomobject]@{
        Name = $Label
        MedianMs = [Math]::Round($median, 3)
        ExitCode = $expected
    }
}

Push-Location $Root
try {
    New-Item -ItemType Directory -Force $OutDir | Out-Null

    $clang = Get-Command clang -ErrorAction Stop

    cargo build --release
    $qyvenc = Get-QyvencPath

    $qyvLl = Join-Path $OutDir "scalar_loop.qyv.ll"
    $qyvExe = Join-Path $OutDir "scalar_loop_qyven.exe"
    $cO0Exe = Join-Path $OutDir "scalar_loop_c_o0.exe"
    $cO2Exe = Join-Path $OutDir "scalar_loop_c_o2.exe"

    & $qyvenc emit-llvm $Kernel -o $qyvLl
    & $clang.Source -O2 $qyvLl -o $qyvExe
    & $clang.Source -O0 $Baseline -o $cO0Exe
    & $clang.Source -O2 $Baseline -o $cO2Exe

    $results = @(
        Invoke-CheckedNative "qyven-llvm-o2" $qyvExe $Runs
        Invoke-CheckedNative "c-o0" $cO0Exe $Runs
        Invoke-CheckedNative "c-o2" $cO2Exe $Runs
    )

    $exitCodeCount = ($results | Select-Object -ExpandProperty ExitCode -Unique).Count
    if ($exitCodeCount -ne 1) {
        throw "Benchmark executables returned different result codes"
    }

    $results | Format-Table -AutoSize
}
finally {
    Pop-Location
}
