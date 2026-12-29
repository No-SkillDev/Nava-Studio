# Local smoke test for an extracted x64 binary distribution. No live destination.
[CmdletBinding()]
param([string]$FFmpegPath)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'Nava.exe'
$manifest = Join-Path $PSScriptRoot 'runtime.sha256'
if (!(Test-Path -LiteralPath $exe) -or !(Test-Path -LiteralPath $manifest)) {
    throw 'Extract the entire Windows package before testing.'
}
$base = [System.IO.Path]::GetFullPath($root) + '\'
$seen = 0
foreach ($line in (Get-Content -LiteralPath $manifest -Encoding UTF8)) {
    if ($line -notmatch '^([a-f0-9]{64})  (.+)$') { throw 'Malformed runtime manifest' }
    $expected = $Matches[1]
    $path = [System.IO.Path]::GetFullPath((Join-Path $root $Matches[2]))
    if (!$path.StartsWith($base,[StringComparison]::OrdinalIgnoreCase)) {throw 'Unexpected file path'}
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $expected) {
        throw "Package file mismatch at $path"
    }
    $seen++
}
if (!$seen) { throw 'Empty manifest' }
"Verified $seen files"
$qa = Join-Path ([System.IO.Path]::GetTempPath()) ('Nava QA ' + [guid]::NewGuid())
$null = New-Item -ItemType Directory -Path $qa
"Local diagnostic directory $qa"
foreach ($mode in 'layout','cpu') {
    $sub = Join-Path $qa $mode
    $argsText = '--check "' + $sub + '" --' + $mode
    $process = Start-Process -FilePath $exe -ArgumentList $argsText -WindowStyle Hidden -PassThru
    if (!$process.WaitForExit(35000) -or $process.ExitCode -ne 0) { throw "Failed check $mode" }
    $last = Get-Content -LiteralPath (Join-Path $sub 'test.log') -Tail 1
    if ($last -ne $(if ($mode -eq 'cpu') {'done'} else {'layout checks complete'})) {
        throw "Incomplete check $mode"
    }
    $report = Get-Content -LiteralPath (Join-Path $sub 'test.log')
    if ($report -notcontains 'engine=Nava Engine 3.1 / libobs 33.0.3 api=0x21000003') {
        throw 'Unexpected engine identity'
    }
    if ($mode -eq 'cpu') {
        $counter = $report | Where-Object { $_ -match '^high_resolution_waits=[0-9]+$' }
        if (!$counter) {throw 'No frame timer diagnostic'}
        if ($counter -eq 'high_resolution_waits=0') {Write-Warning 'Using fallback timing'}
        "$counter"
    }
    "$mode passed"
}
$clips = @(Get-ChildItem -LiteralPath (Join-Path $qa 'cpu') -Filter '*.mkv')
if ($clips.Count -ne 1 -or $clips[0].Length -lt 10000) {throw 'Missing test clip'}
if ($FFmpegPath) {
    & $FFmpegPath -v error -xerror -i $clips[0].FullName -f null -
    if ($LASTEXITCODE) {throw 'Failed to decode clip'}
    "Video decoded"
}
'Local checks completed. The diagnostic directory is kept for inspection.'
