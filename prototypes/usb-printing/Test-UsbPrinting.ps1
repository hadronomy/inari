#Requires -RunAsAdministrator
<#
Asks the four questions of docs/connectivity/security.md#prove-this-first.

It runs the probe as LocalService, the account of the Agent, through a temporary
scheduled task. It changes no driver, no queue, and nothing of the installed Agent.
It prints up to five receipts, some of them cut short on purpose.
#>
param(
    [string] $Probe = (Join-Path $PSScriptRoot 'usb-printing-probe.exe'),
    # Only checks that the probe runs as LocalService and finds the printer.
    [switch] $ListOnly
)
$ErrorActionPreference = 'Stop'

$task = 'InariUsbPrintingProbe'
$folder = Join-Path $env:ProgramData "InariUsbPrintingProbe-$PID"
$report = Join-Path $PSScriptRoot ("usb-printing-{0:yyyyMMdd-HHmmss}.txt" -f (Get-Date))
$localService = '*S-1-5-19'
$administrators = '*S-1-5-32-544'
$system = '*S-1-5-18'

function Write-Report([string] $Text) {
    Write-Host $Text
    Add-Content -Path $report -Value $Text -Encoding utf8
}

function Invoke-Native([string] $File, [string[]] $Arguments) {
    & $File @Arguments | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "$File failed with exit code $LASTEXITCODE" }
}

function Invoke-Probe([string] $Title, [string] $Arguments, [int] $Limit) {
    Write-Report "`n## $Title"
    Write-Report "command: probe $Arguments"
    $output = Join-Path $folder 'out\output.txt'
    Remove-Item $output -ErrorAction Ignore
    $action = New-ScheduledTaskAction -Execute "$env:SystemRoot\System32\cmd.exe" `
        -Argument "/d /c `"`"$folder\probe.exe`" $Arguments > `"$output`" 2>&1`""
    $principal = New-ScheduledTaskPrincipal -UserId 'S-1-5-19' -LogonType ServiceAccount
    Register-ScheduledTask -TaskName $task -Action $action -Principal $principal -Force | Out-Null
    Start-ScheduledTask -TaskName $task
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 250
        $info = Get-ScheduledTaskInfo -TaskName $task
        $state = (Get-ScheduledTask -TaskName $task).State
        # 0x41303 means that the task did not start yet.
        $ended = $state -ne 'Running' -and $info.LastTaskResult -ne 0x41303
    } until ($ended -or $clock.Elapsed.TotalSeconds -gt $Limit)
    if (Test-Path $output) { Get-Content $output | ForEach-Object { Write-Report $_ } }
    if (-not $ended) {
        # This is the answer "no" to question 3: Windows never gave the write back.
        Write-Report "result=hung after_s=$Limit"
        Stop-ScheduledTask -TaskName $task
        Get-Process -Name 'probe' -ErrorAction Ignore | Where-Object Path -EQ "$folder\probe.exe" |
            Stop-Process -Force -ErrorAction Continue
    }
}

function Confirm-Step([string] $Text) { Read-Host "`n>> $Text Then press Enter" | Out-Null }
function Read-Answer([string] $Question) { Write-Report "$Question => $(Read-Host "`n?? $Question")" }

try {
    New-Item -ItemType Directory -Path "$folder\out" -Force | Out-Null
    Invoke-Native icacls @($folder, '/inheritance:r', '/grant:r',
        "${administrators}:(OI)(CI)F", "${system}:(OI)(CI)F", "${localService}:(OI)(CI)RX")
    Invoke-Native icacls @("$folder\out", '/grant', "${localService}:(OI)(CI)M")
    Copy-Item $Probe "$folder\probe.exe"

    Write-Report "date: $(Get-Date -Format o)"
    Write-Report "windows: $([Environment]::OSVersion.Version)"
    Write-Report "probe: $((Get-FileHash "$folder\probe.exe").Hash)"
    Write-Report 'queues on USB ports:'
    Get-Printer | Where-Object PortName -Like 'USB*' |
        ForEach-Object { Write-Report "  $($_.Name) | $($_.DriverName) | $($_.PortName)" }

    Invoke-Probe 'Questions 1 and 2: LocalService opens the printer beside its queue' 'list' 30
    if ($ListOnly) { return }
    if (-not (Select-String -Path $report -Pattern '^open=yes' -Quiet)) {
        Write-Report 'The printer did not open, so the other steps cannot run.'
        return
    }

    Confirm-Step 'Make sure that no till prints now, and that the printer has paper.'
    Invoke-Probe 'The INARI check receipt' 'print inari 30' 60
    Read-Answer 'Is the receipt complete, sharp, and cut? Do both codes scan?'
    Invoke-Probe 'The MIZONA receipt' 'print mizona 30' 60
    Read-Answer 'Is the receipt complete, sharp, and cut? Do both codes scan?'

    Write-Host "`nIn the next 30 seconds: open the cover, wait 5 seconds, close it."
    Invoke-Probe 'Question 4: the status while the cover opens' 'watch 30' 60
    Write-Host "`nIn the next 40 seconds: take the paper out, wait 5 seconds, put it back."
    Invoke-Probe 'Question 4: the status while the paper is out' 'watch 40' 70

    Confirm-Step 'Take the paper out and close the cover.'
    Invoke-Probe 'Question 3: a write with no paper' 'print mizona 10' 40
    Confirm-Step 'Put the paper back.'
    Read-Answer 'Did it print anything by itself? What?'
    Invoke-Probe 'Drop the unfinished receipt' 'reset' 30
    Invoke-Probe 'The next receipt after a cancelled one' 'print inari 30' 60
    Read-Answer 'Is this receipt complete and correct?'

    Write-Host "`nSwitch the printer off as soon as it starts to print."
    Invoke-Probe 'Question 3: the printer loses power during a write' 'print mizona 15' 45
    Invoke-Probe 'The printer is off' 'list' 30
    Confirm-Step 'Switch the printer on and wait until it is ready.'
    Invoke-Probe 'The printer is back' 'list' 30
    Read-Answer 'Did it print anything by itself after power came back? What?'
} finally {
    Unregister-ScheduledTask -TaskName $task -Confirm:$false -ErrorAction Ignore
    Remove-Item $folder -Recurse -Force -ErrorAction Continue
    Write-Host "`nReport: $report"
}
