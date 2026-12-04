param([string]$Src, [string]$Cells, [string]$OutA, [string]$OutB, [string]$Log)
# Headless Excel: fill test games into a COPY of the tracker, recalc, save two variants with cached values.
# All COM access goes through IDispatch reflection: the PowerShell adapter silently yields $null
# for objects it first touched while Excel was busy.
$ErrorActionPreference = 'Stop'
function Say($m) { "$(Get-Date -Format HH:mm:ss) $m" | Out-File -FilePath $Log -Append -Encoding utf8 }
$BF = [Reflection.BindingFlags]
function Retry([scriptblock]$b, [int]$seconds = 300) {
    $until = (Get-Date).AddSeconds($seconds)
    while ($true) {
        try { $r = & $b; return , $r }   # the comma stops PowerShell from enumerating COM collections
        catch {
            if ((Get-Date) -gt $until) { throw }
            Start-Sleep -Milliseconds 700
        }
    }
}
function PGet($o, [string]$n, [object[]]$a = @()) { Retry { , [System.__ComObject].InvokeMember($n, $BF::GetProperty, $null, $o, $a) } }
function PSet($o, [string]$n, $v) { Retry { [void][System.__ComObject].InvokeMember($n, $BF::SetProperty, $null, $o, @($v)) } }
function PCall($o, [string]$n, [object[]]$a = @(), [int]$seconds = 300) { Retry { , [System.__ComObject].InvokeMember($n, $BF::InvokeMethod, $null, $o, $a) } $seconds }
function Sheet($wb, [string]$name) { PGet (PGet $wb 'Worksheets') 'Item' @($name) }
function SetCell($ws, [string]$addr, $v) { PSet (PGet $ws 'Range' @($addr)) 'Value2' $v }
function WaitCalc($xl) { Retry { if ([int](PGet $xl 'CalculationState') -ne 0) { throw 'calculating' } } 900 }

$before = @(Get-Process EXCEL -ErrorAction SilentlyContinue | ForEach-Object Id)
$xl = $null
$mine = @()
try {
    $xl = New-Object -ComObject Excel.Application
    Start-Sleep -Seconds 3
    $mine = @(Get-Process EXCEL -ErrorAction SilentlyContinue | Where-Object { $before -notcontains $_.Id } | ForEach-Object Id)
    Say "excel pid $($mine -join ',')"
    PSet $xl 'DisplayAlerts' $false
    $books = PGet $xl 'Workbooks'
    $blank = PCall $books 'Add'
    PSet $xl 'Calculation' (-4135)   # manual
    Say 'opening'
    $wb = PCall $books 'Open' @($Src, 0, $false) 1
    if ($null -eq $wb) { throw 'Open returned nothing' }
    Say "opened: $(PGet $wb 'Name'), sheets $(PGet (PGet $wb 'Worksheets') 'Count')"
    $ws = Sheet $wb 'Games'
    Say "got sheet $(PGet $ws 'Name')"
    foreach ($line in [System.IO.File]::ReadAllLines($Cells, [System.Text.Encoding]::UTF8)) {
        if (-not $line) { continue }
        $p = $line.Split("`t")
        if ($p[1] -eq 'n') { $v = [double]::Parse($p[2], [Globalization.CultureInfo]::InvariantCulture) } else { $v = [string]$p[2] }
        SetCell $ws $p[0] $v
    }
    Say 'filled; calculating A'
    [void](PCall $xl 'CalculateFull')
    WaitCalc $xl
    Say 'calculated A'
    [void](PCall $wb 'SaveCopyAs' @($OutA))
    Say 'saved A'
    SetCell (Sheet $wb 'Settings') 'B2' 'Combine'
    SetCell (Sheet $wb 'Content') 'B6' 'No'
    [void](PCall $xl 'CalculateFull')
    WaitCalc $xl
    Say 'calculated B'
    [void](PCall $wb 'SaveCopyAs' @($OutB))
    Say 'saved B'
    [void](PCall $wb 'Close' @($false) 30)
    Say 'DONE'
}
catch {
    $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }
    Say "ERROR: $($e.Message) @ line $($_.InvocationInfo.ScriptLineNumber)"
}
finally {
    try { if ($xl) { $xl.Quit() } } catch { }
    Start-Sleep -Seconds 2
    foreach ($id in $mine) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
}
