# Windows loopback check. Uses built-in scenes with no personal capture inputs.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$FFmpegPath,
    [switch]$Endurance,
    [switch]$Reverse,
    [ValidateRange(1,7200)][int]$SoakSeconds
)
$ErrorActionPreference='Stop'
if($SoakSeconds -and $Endurance){throw 'Use either scene switching or a timed soak.'}
if($SoakSeconds){
    $drive=[System.IO.DriveInfo]::new([System.IO.Path]::GetPathRoot([System.IO.Path]::GetTempPath()))
    if($drive.AvailableFreeSpace -lt (1024MB + $SoakSeconds * 800000)){
        throw 'Not enough free space for both local output files'
    }
}
$client=$null
$root = Split-Path -Parent $PSScriptRoot
$exe=Join-Path $root 'Nava.exe'
$ff=(Get-Item -LiteralPath $FFmpegPath).FullName
$dir=Join-Path ([System.IO.Path]::GetTempPath()) ('Nava Stream '+[guid]::NewGuid())
$null=New-Item $dir -ItemType Directory
"Local diagnostic directory $dir"
$arg='-hide_banner -listen 1 -timeout 18 -i rtmp://127.0.0.1:19359/live/test -c copy live.flv'
$receiver=Start-Process -FilePath $ff -ArgumentList $arg -WorkingDirectory $dir -WindowStyle Hidden -RedirectStandardError "$dir\receiver.txt" -PassThru
try {
    Start-Sleep -Milliseconds 500
    if($receiver.HasExited){throw "Local RTMP receiver unavailable. Check port 19359 and receiver.txt."}
    $opts='--check "'+$dir+'" --dual --shared --continuous --stream-layout'
    if($Endurance){$opts+=' --endurance'}
    if($SoakSeconds){$opts+=" --soak=$SoakSeconds --mode=1080,30,2500,0"}
    if($Reverse){$opts+=' --reverse'}
    $client=Start-Process -FilePath $exe -ArgumentList $opts -WindowStyle Hidden -RedirectStandardOutput "$dir/engine.txt" -RedirectStandardError "$dir/error.log" -PassThru
    if(!$client.WaitForExit(115000 + 1100*$SoakSeconds) -or $client.ExitCode){throw 'Nava stream test failed. Inspect test.log and error.log.'}
    if(!$receiver.WaitForExit(15000)){throw 'RTMP listener timeout'}
    $report=Get-Content -LiteralPath "$dir\test.log"
    if($report[-1] -ne 'done' -or !($report -match 'Shared video and audio encoders verified') -or !($report -match 'stream Live measured_kbps=Some\([1-9]')){throw 'Missing success, encoder or throughput evidence'}
    if($SoakSeconds){
        $stats=@($report -match '^\d+ fps=')
        if($stats.Count -lt [Math]::Ceiling($SoakSeconds*4/3)){throw 'Incomplete timing data'}
        if(($stats -match 'network_drops=[1-9]') -or $receiver.ExitCode){throw 'RTMP transport failure'}
        $stats[-1]
    }
    if(@(Get-ChildItem "$dir\live-*.bgrx").Count -ne 8){throw 'Missing localized stream render'}
    $files=@(Get-ChildItem "$dir\*.mkv","$dir\*.flv")
    if($files.Count -ne 2){throw 'Both local and live files are required'}
    foreach($clip in $files){
        & $ff -v error -xerror -i $clip.FullName -f null -
        if($LASTEXITCODE){throw "Decode failed for $($clip.Name)"}
    }
    'Both files decoded. Shared encoders, stream activity and localized controls verified.'
} finally {
    if($client -and !$client.HasExited){$client.Kill();$client.WaitForExit()}
    if(!$receiver.HasExited){$receiver.Kill();$receiver.WaitForExit()}
}
