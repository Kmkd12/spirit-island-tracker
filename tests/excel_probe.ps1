param([string]$Src, [string]$Cells, [string]$OutC, [string]$Probe, [string]$Log)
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


function ColName([int]$n) { $s = ''; while ($n -gt 0) { $m = ($n - 1) % 26; $s = [char](65 + $m) + $s; $n = [int][math]::Floor(($n - 1) / 26) }; $s }
$areas = @(
    @('Spirits', 3, 3, 14, 7), @('Adversaries', 3, 3, 10, 15), @('Scenarios', 3, 3, 18, 7),
    @('Spirit Combos', 3, 4, 12, 13), @('Adversary Combos', 3, 4, 10, 13), @('Scenario Combos', 3, 4, 18, 13),
    @('Adversary Scenario Combos', 3, 4, 18, 11), @('Spirit-Adversary-Scenario Combo', 6, 3, 40, 12)
)
function ProbeAll($wb, [string]$tag) {
    $sb = New-Object System.Text.StringBuilder
    foreach ($a in $areas) {
        $ws = Sheet $wb $a[0]
        for ($r = $a[1]; $r -le $a[3]; $r++) {
            for ($c = $a[2]; $c -le $a[4]; $c++) {
                $addr = "$(ColName $c)$r"
                $rg = PGet $ws 'Range' @($addr)
                $col = [int](PGet (PGet (PGet $rg 'DisplayFormat') 'Interior') 'Color')
                $hex = '{0:X2}{1:X2}{2:X2}' -f ($col -band 255), (($col -shr 8) -band 255), (($col -shr 16) -band 255)
                $txt = ([string](PGet $rg 'Text')).Replace("`n", '\n').Replace("`t", ' ')
                [void]$sb.AppendLine("$tag`t$($a[0])`t$addr`t$hex`t$txt")
            }
        }
    }
    [System.IO.File]::AppendAllText($Probe, $sb.ToString(), [System.Text.Encoding]::UTF8)
}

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
    PSet $xl 'Calculation' (-4135)
    Say 'opening'
    $wb = PCall $books 'Open' @($Src, 0, $false) 1
    if ($null -eq $wb) { throw 'Open returned nothing' }
    Say 'opened'
    ProbeAll $wb 'empty'
    Say 'probed empty'
    $ws = Sheet $wb 'Games'
    foreach ($line in [System.IO.File]::ReadAllLines($Cells, [System.Text.Encoding]::UTF8)) {
        if (-not $line) { continue }
        $p = $line.Split("`t")
        if ($p[1] -eq 'n') { $v = [double]::Parse($p[2], [Globalization.CultureInfo]::InvariantCulture) } else { $v = [string]$p[2] }
        SetCell $ws $p[0] $v
    }
    [void](PCall $xl 'CalculateFull'); WaitCalc $xl
    Say 'calculated'
    ProbeAll $wb 'filled'
    Say 'probed filled'
    $rz = Sheet $wb 'Randomizer'
    SetCell $rz 'A3' 'Yes'
    SetCell $rz 'A4' ([double]6)
    [void](PCall $xl 'Calculate'); WaitCalc $xl
    [void](PCall $wb 'SaveCopyAs' @($OutC))
    Say 'saved C'
    foreach ($n in 'Spirit Combos', 'Adversary Combos', 'Scenario Combos', 'Adversary Scenario Combos') { SetCell (Sheet $wb $n) 'A3' 'Win Rate' }
    SetCell (Sheet $wb 'Spirit-Adversary-Scenario Combo') 'B2' 'Win Rate'
    [void](PCall $xl 'Calculate'); WaitCalc $xl
    ProbeAll $wb 'rate'
    Say 'probed rate'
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
