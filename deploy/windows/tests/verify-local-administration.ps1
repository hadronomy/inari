<#
.SYNOPSIS
Proves protected local administration with a real service and real accounts.

.DESCRIPTION
Packs the given inari.exe into a throwaway MSIX, installs it as the InariAgent
service, and runs the stage 1 acceptance scenarios from
docs/connectivity/local-administration.md. It creates a certificate, a local
user, and a package, and removes them at the end.

Use a disposable machine. The script stops if an InariAgent service exists,
because an Agent Host in production has one.
#>
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Executable)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$Service = "InariAgent"
$ServiceSid = "S-1-5-80-877785118-1935851403-3456091587-835801115-153585758"
$PipeName = "Inari.Agent.Registration"
$PackageName = "Inari.LocalAdministrationAcceptance"
$Publisher = "CN=Inari local administration acceptance"
$StandardUser = "inari-standard"
$MaximumMemory = 40MB

if (Get-Service $Service -ErrorAction SilentlyContinue) {
    throw "This machine already runs $Service. Use a disposable machine."
}
if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    ).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw "Run this script as an administrator."
}

function Assert([bool]$Condition, [string]$Message) {
    if (-not $Condition) { throw "FAILED: $Message" }
    Write-Host "ok  $Message"
}

function Get-SdkTool([string]$Name) {
    $Root = Get-ItemPropertyValue "HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots" "KitsRoot10"
    $Tool = Get-ChildItem (Join-Path $Root "bin\10.*\x64\$Name") | Sort-Object FullName | Select-Object -Last 1
    if ($null -eq $Tool) { throw "The Windows SDK has no $Name." }
    return $Tool.FullName
}

function Invoke-Inari([string[]]$Arguments, [pscredential]$Credential) {
    $Output = Join-Path $Shared ([guid]::NewGuid())
    $Options = @{
        FilePath = $Inari; ArgumentList = $Arguments; WorkingDirectory = $Shared
        RedirectStandardOutput = "$Output.out"; RedirectStandardError = "$Output.err"
        PassThru = $true
    }
    if ($Credential) { $Options.Credential = $Credential }
    $Process = Start-Process @Options
    # Reading the handle now lets PowerShell return the exit code later.
    $null = $Process.Handle
    if (-not $Process.WaitForExit(20000)) { $Process.Kill(); throw "inari $Arguments did not end." }
    return [pscustomobject]@{
        ExitCode = $Process.ExitCode
        Text = (Get-Content "$Output.out", "$Output.err" -Raw) -join ""
    }
}

function Wait-Until([scriptblock]$Condition, [string]$Message) {
    $Deadline = [DateTime]::UtcNow.AddSeconds(20)
    while (-not (& $Condition)) {
        if ([DateTime]::UtcNow -gt $Deadline) { throw "FAILED: $Message, within 20 seconds" }
        Start-Sleep -Milliseconds 100
    }
    Write-Host "ok  $Message"
}

$Shared = Join-Path $env:PUBLIC "inari-acceptance"
$Layout = Join-Path $Shared "package"
$Inari = Join-Path $Shared "inari.exe"
$null = New-Item $Layout -ItemType Directory -Force
Copy-Item $Executable $Inari
Copy-Item $Executable (Join-Path $Layout "inari.exe")
# Both restricted callers read the executable and write their result here.
& icacls.exe $Shared /grant "*S-1-5-32-545:(OI)(CI)M" | Out-Null
$Certificate = $null
$Failures = [Collections.Generic.List[string]]::new()

# One failed scenario must not hide the result of the next.
function Invoke-Scenario([string]$Name, [scriptblock]$Steps) {
    Write-Host "`n$Name"
    try { & $Steps }
    catch {
        $Failures.Add("$Name`: $_")
        Write-Host "$_`n$($_.ScriptStackTrace)"
    }
}

try {
    # A transparent pixel is enough for a package that nobody sees.
    [IO.File]::WriteAllBytes((Join-Path $Layout "logo.png"), [Convert]::FromBase64String(
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="))
    Set-Content (Join-Path $Layout "AppxManifest.xml") -Encoding utf8 @"
<?xml version="1.0" encoding="utf-8"?>
<Package
  xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:desktop6="http://schemas.microsoft.com/appx/manifest/desktop/windows10/6"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap desktop6 rescap">
  <Identity Name="$PackageName" Publisher="$Publisher" Version="1.0.0.0" ProcessorArchitecture="x64" />
  <Properties>
    <DisplayName>Inari local administration acceptance</DisplayName>
    <PublisherDisplayName>Inari</PublisherDisplayName>
    <Logo>logo.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.22000.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Resources><Resource Language="en-us" /></Resources>
  <Applications>
    <Application Id="Inari" Executable="inari.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements AppListEntry="none" DisplayName="Inari" Description="Inari"
        BackgroundColor="transparent" Square44x44Logo="logo.png" Square150x150Logo="logo.png" />
      <Extensions>
        <desktop6:Extension Category="windows.service" Executable="inari.exe" EntryPoint="Windows.FullTrustApplication">
          <desktop6:Service Name="$Service" StartupType="manual" StartAccount="localService" Arguments="service" />
        </desktop6:Extension>
      </Extensions>
    </Application>
  </Applications>
  <Capabilities>
    <rescap:Capability Name="runFullTrust" />
    <rescap:Capability Name="packagedServices" />
  </Capabilities>
</Package>
"@

    Write-Host "`n1. The package installs the service"
    $Msix = Join-Path $Shared "inari.msix"
    & (Get-SdkTool "makeappx.exe") pack /o /d $Layout /p $Msix | Out-Host
    Assert ($LASTEXITCODE -eq 0) "makeappx accepts the manifest"
    $Certificate = New-SelfSignedCertificate -Type Custom -Subject $Publisher -KeyUsage DigitalSignature `
        -CertStoreLocation "Cert:\LocalMachine\My" `
        -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
    $PublicCertificate = Join-Path $Shared "acceptance.cer"
    $null = Export-Certificate -Cert $Certificate -FilePath $PublicCertificate
    $null = Import-Certificate $PublicCertificate -CertStoreLocation "Cert:\LocalMachine\TrustedPeople"
    & (Get-SdkTool "signtool.exe") sign /fd SHA256 /sm /sha1 $Certificate.Thumbprint $Msix | Out-Host
    Assert ($LASTEXITCODE -eq 0) "signtool signs the package"
    Add-AppxPackage $Msix
    $Installed = Get-CimInstance Win32_Service -Filter "Name='$Service'"
    Assert ($null -ne $Installed) "the package registers $Service"
    Assert ($Installed.StartName -eq "NT AUTHORITY\LocalService") "the service runs as LocalService"
    & sc.exe qsidtype $Service | Out-Host
    Start-Service $Service
    Assert ((Get-Service $Service).Status -eq "Running") "the service starts"

    Invoke-Scenario "2. An Agent Administrator reads the status" {
        $Timer = [Diagnostics.Stopwatch]::StartNew()
        $Status = Invoke-Inari @("status")
        $Timer.Stop()
        Write-Host $Status.Text
        Assert ($Status.ExitCode -eq 0 -and $Status.Text -match "Agent\s+ready") "inari status prints ready"
        Assert ($Status.Text -match "Boot\s+[0-9a-f]{32}") "inari status prints the boot identity"
        Assert ($Timer.ElapsedMilliseconds -lt 1000) "it takes $($Timer.ElapsedMilliseconds) ms, below 1000"

        $Pipe = [IO.Pipes.NamedPipeClientStream]::new(".", $PipeName,
            [IO.Pipes.PipeAccessRights]"ReadData, ReadPermissions, Synchronize",
            [IO.Pipes.PipeOptions]::None, [Security.Principal.TokenImpersonationLevel]::Identification,
            [IO.HandleInheritability]::None)
        try {
            $Pipe.Connect(2000)
            $Security = [IO.Pipes.PipesAclExtensions]::GetAccessControl($Pipe)
        }
        finally { $Pipe.Dispose() }
        Write-Host $Security.GetSecurityDescriptorSddlForm("Owner, Group, Access")
        Assert ($Security.GetOwner([Security.Principal.SecurityIdentifier]).Value -eq $ServiceSid) `
            "NT SERVICE\$Service owns the pipe"
        $Callers = $Security.GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier]).
            IdentityReference.Value | Sort-Object
        Assert (($Callers -join " ") -eq "$ServiceSid S-1-5-32-544" -or ($Callers -join " ") -eq "S-1-5-32-544 $ServiceSid") `
            "only the service and Administrators are on the access list"
    }

    Invoke-Scenario "3. A watcher follows a restart" {
        $WatchLog = Join-Path $Shared "watch.log"
        $Watch = Start-Process $Inari @("status", "--watch") -PassThru -RedirectStandardOutput $WatchLog
        Wait-Until { (Get-Content $WatchLog -ErrorAction SilentlyContinue) -match "^ready" } "the watcher prints ready"
        Restart-Service $Service
        Wait-Until { @((Get-Content $WatchLog) -match "^ready").Count -ge 2 } "the watcher reconnects after the restart"
        $Watch.Kill()
        $Lines = Get-Content $WatchLog
        Write-Host ($Lines -join "`n")
        Assert (($Lines -match "^gap").Count -ge 1) "the watcher reports the gap"
        $Boots = $Lines -match "^ready" | ForEach-Object { ($_ -split "boot ")[1] } | Sort-Object -Unique
        Assert (@($Boots).Count -ge 2) "the boot identity changes"
    }

    Invoke-Scenario "4. Other callers are refused" {
        $Password = [Convert]::ToBase64String([Security.Cryptography.RandomNumberGenerator]::GetBytes(24)) + "aA1!"
        $Secret = ConvertTo-SecureString $Password -AsPlainText -Force
        $null = New-LocalUser $StandardUser -Password $Secret -AccountNeverExpires
        Add-LocalGroupMember -SID "S-1-5-32-545" -Member $StandardUser
        $Standard = Invoke-Inari @("status") ([pscredential]::new($StandardUser, $Secret))
        Write-Host $Standard.Text
        Assert ($Standard.ExitCode -eq 4) "a standard user gets access denied"

        # An administrator without elevation holds the group as deny-only. runas makes
        # the same kind of token on a machine where UAC is off.
        $Filtered = Join-Path $Shared "filtered.txt"
        & runas.exe /trustlevel:0x20000 "cmd.exe /v:on /c `"$Inari status >nul 2>&1 & echo !errorlevel!> $Filtered`"" | Out-Host
        Wait-Until { (Test-Path $Filtered) -and (Get-Content $Filtered) } "the caller without elevation ends"
        Assert ((Get-Content $Filtered).Trim() -eq "4") "an administrator without elevation gets access denied"
    }

    Invoke-Scenario "5. Nobody can take the place of the Agent" {
        $ServiceProcess = (Get-CimInstance Win32_Service -Filter "Name='$Service'").ProcessId
        $Sockets = @(Get-NetUDPEndpoint -OwningProcess $ServiceProcess)
        Write-Host ($Sockets | Format-Table LocalAddress, LocalPort | Out-String)
        Assert ($Sockets.Count -ge 1 -and @($Sockets | Where-Object LocalAddress -ne "127.0.0.1").Count -eq 0) `
            "the endpoint listens on loopback only"

        # The control pipe shows that this machine carries remote pipes at all.
        $Control = [IO.Pipes.NamedPipeServerStream]::new("Inari.Acceptance.Control")
        $ControlOpens = try { [IO.File]::Open("\\localhost\pipe\Inari.Acceptance.Control", "Open", "ReadWrite").Dispose(); $true } catch { $false }
        $Control.Dispose()
        $AgentOpens = try { [IO.File]::Open("\\localhost\pipe\$PipeName", "Open", "Read").Dispose(); $true } catch { $false }
        if ($ControlOpens) { Assert (-not $AgentOpens) "a remote caller cannot open the pipe" }
        else { Write-Warning "NOT PROVEN: this machine carries no remote pipes, so the remote rejection is untested." }

        Stop-Service $Service
        $Squatter = [IO.Pipes.NamedPipeServerStream]::new($PipeName, "InOut", 4)
        try {
            $Fooled = Invoke-Inari @("status")
            Write-Host $Fooled.Text
            Assert ($Fooled.ExitCode -eq 1 -and $Fooled.Text -match "belongs to") "inari refuses a pipe of another owner"
            try { Start-Service $Service -ErrorAction Stop } catch { Write-Host $_.Exception.Message }
            Wait-Until { (Get-Service $Service).Status -eq "Stopped" } "the service stops when the name is taken"
            $Code = (Get-CimInstance Win32_Service -Filter "Name='$Service'").ServiceSpecificExitCode
            Assert ($Code -eq 2) "the service reports code 2, a taken channel"
        }
        finally { $Squatter.Dispose() }
        Start-Service $Service
        Assert ((Invoke-Inari @("status")).ExitCode -eq 0) "the Agent recovers when the name is free"
    }

    Invoke-Scenario "6. The Agent stays inside its memory budget" {
        foreach ($Attempt in 1..30) { $null = Invoke-Inari @("status") }
        $ServiceProcess = (Get-CimInstance Win32_Service -Filter "Name='$Service'").ProcessId
        $Memory = (Get-Process -Id $ServiceProcess).WorkingSet64
        Assert ($Memory -le $MaximumMemory) ("the working set is {0:N1} MiB, at most 40" -f ($Memory / 1MB))
    }

    if ($Failures.Count -gt 0) {
        throw "$($Failures.Count) scenarios failed:`n$($Failures -join "`n")"
    }
}
finally {
    Stop-Service $Service -ErrorAction SilentlyContinue
    Get-AppxPackage $PackageName | Remove-AppxPackage -ErrorAction Continue
    Remove-LocalUser $StandardUser -ErrorAction SilentlyContinue
    if ($Certificate) {
        Remove-Item "Cert:\LocalMachine\My\$($Certificate.Thumbprint)" -ErrorAction SilentlyContinue
        Remove-Item "Cert:\LocalMachine\TrustedPeople\$($Certificate.Thumbprint)" -ErrorAction SilentlyContinue
    }
    Remove-Item $Shared -Recurse -Force -ErrorAction SilentlyContinue
}
