# PowerShell 7. Start this after recording and loopback streaming are active.
param(
    [Parameter(Mandatory)][ValidateRange(1,2147483647)][int]$Target,
    [Parameter(Mandatory)][ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$Label,
    [string]$Directory = (Get-Location).Path,
    [switch]$NvidiaClocks
)
$ErrorActionPreference='Stop'
$root=(Get-Item -LiteralPath $Directory).FullName
$table=Join-Path $root "$Label.csv"
$freq=Join-Path $root "$Label-clocks.csv"
if ((Test-Path -LiteralPath $table) -or ($NvidiaClocks -and (Test-Path -LiteralPath $freq))) {
    throw 'Choose a new trial name.'
}
$clock=$null
try {
if ($NvidiaClocks) {
    $smi = (Get-Command nvidia-smi.exe -CommandType Application -ErrorAction Stop).Source
    $clock = Start-Process $smi -ArgumentList '--query-gpu=clocks.video,clocks.gr,utilization.encoder,utilization.gpu,power.draw,pstate --format=csv,noheader,nounits -lms 750' -WindowStyle Hidden -PassThru -RedirectStandardOutput $freq
}
$ids=@($Target)
$cpu=@{};$watch=[Diagnostics.Stopwatch]::StartNew()
$prev=0.0
$ErrorActionPreference='Stop'
$rows=foreach($i in 0..15){
 if($i){$gpu=(Get-Counter "\GPU Engine(pid_$($Target)_*engtype_*)\Utilization Percentage" -ErrorAction SilentlyContinue).CounterSamples; if(!$gpu -or !($gpu|Where-Object InstanceName -like '*engtype_videoencode*')){throw 'GPU counters missing'}}
 $procs=Get-Process -Id $ids -ErrorAction Stop
 $elapsed=$watch.Elapsed.TotalSeconds
 $value=0;$mem=0
 foreach ($pr in $procs){$value+=$pr.CPU-$cpu[$pr.Id];$cpu[$pr.Id]=$pr.CPU;$mem+=$pr.WorkingSet64}
 if($i){[pscustomobject]@{App=$Label;Sample=$i;Seconds=[math]::Round($elapsed,3);CPU=[math]::Round(100*$value/(($elapsed-$prev)*[Environment]::ProcessorCount),3);RAM=[math]::Round($mem/1MB,1);Encode=($gpu|Where-Object InstanceName -like '*engtype_videoencode*'|Measure-Object -Property CookedValue -Sum).Sum;Render=($gpu|Where-Object InstanceName -like '*engtype_3D'|Measure-Object -Property CookedValue -Sum).Sum}}
 $prev=$elapsed
}
$rows|Export-Csv -LiteralPath $table -NoClobber -NoTypeInformation
$rows|Format-Table
} finally {
    if($clock -and !$clock.HasExited){$clock.Kill();$clock.WaitForExit()}
}
