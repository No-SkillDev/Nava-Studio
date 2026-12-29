param([Parameter(Mandatory)][string]$Root,[Parameter(Mandatory)][string]$Data)
$ErrorActionPreference='Stop'
$Root=(Resolve-Path $Root).Path
$Data=[System.IO.Path]::GetFullPath($Data)
$legacy=$env:NAVA_LEGACY_WAIT
try {
 foreach ($test in 'legacy','timer') {
   if ($test -eq 'legacy') {$env:NAVA_LEGACY_WAIT='1'} else {Remove-Item Env:NAVA_LEGACY_WAIT -ErrorAction SilentlyContinue}
   $d=Join-Path $Data $test
   $null=New-Item $d -ItemType Directory
   $proc=Start-Process "$Root\Nava.exe" -ArgumentList "--check ""$d"" --baseline --shared --mode=1080,60,12000,0" -WindowStyle Hidden -PassThru -RedirectStandardError "$d/err.txt" -RedirectStandardOutput "$d/out.txt"
   Start-Sleep -Seconds 4
   $t=[Diagnostics.Stopwatch]::StartNew()
   $before=(Get-Process -Id $proc.Id).CPU
   Start-Sleep -Seconds 22
   $after=(Get-Process -Id $proc.Id).CPU
   $elapsed=$t.Elapsed.TotalSeconds
   $cpu=100*($after-$before)/([Environment]::ProcessorCount*$elapsed)
   if(!$proc.WaitForExit(17000) -or $proc.ExitCode -ne 0) {throw "failed $test"}
   $lines=Get-Content "$d/test.log"
   $waits=[int](($lines -match '^high_resolution_waits=')[0].Split('=')[1])
   if (($waits -gt 0) -ne ($test -eq 'timer')) {throw 'Unexpected timer state'}
   "$test CPU=$([math]::Round($cpu,3))% process seconds=$($after-$before) elapsed=$elapsed threads=$([Environment]::ProcessorCount) waits=$waits"
   $lines[-4..-1]
 }
} finally {$env:NAVA_LEGACY_WAIT=$legacy}
