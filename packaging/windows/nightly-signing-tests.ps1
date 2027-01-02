param(
  [Parameter(Mandatory=$true)][string] $FixtureRoot,
  [string] $PackagingRoot = $PSScriptRoot,
  [switch] $PhaseGuardOnly
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PackagingRoot 'nightly.ps1') -FunctionsOnly
$sign = Join-Path $PackagingRoot 'sign.ps1'
function Assert-Policy([bool] $Value, [string] $Message) { if (-not $Value) { throw $Message } }
$signSource = Get-Content -LiteralPath $sign -Raw
$versionMarker = "`$trustedSigningClientVersion = '1.0.95'"
$hashMarker = "`$trustedSigningClientSha256 = '3bfcf1e0a3cb42af1692f0a8ed45c15de070c2de86f28a59b2795d904d8a920f'"
$uriMarker = '$packageUri = "https://api.nuget.org/v3-flatcontainer/microsoft.trusted.signing.client/$trustedSigningClientVersion/microsoft.trusted.signing.client.$trustedSigningClientVersion.nupkg"'
$downloadMarker = 'Invoke-WebRequest -Uri $packageUri -OutFile $pkg'
$verifyMarker = '$actualPackageSha256 = (Get-FileHash -LiteralPath $pkg -Algorithm SHA256).Hash.ToLowerInvariant()'
$comparisonMarker = 'if ($actualPackageSha256 -cne $trustedSigningClientSha256) {'
$throwMarker = 'throw "Microsoft.Trusted.Signing.Client $trustedSigningClientVersion SHA-256 mismatch"'
$extractMarker = 'Expand-Archive -Path $pkg'

# Match the refusal as one block so an unrelated throw cannot satisfy the guard.
function Test-ClientSource([string] $Source) {
  $guard = @($comparisonMarker, $throwMarker, '}') -join "`n"
  $previous = -1
  foreach ($marker in @($versionMarker, $hashMarker, $uriMarker, $downloadMarker, $verifyMarker, $guard, $extractMarker)) {
    $offset = $Source.IndexOf("`n$marker", [StringComparison]::Ordinal)
    if ($offset -lt 0 -or $offset -le $previous) { return $false }
    $previous = $offset
  }
  return $true
}

# Only inspect text, including the broken variants below. No package or credentials are needed.
$signSource = ($signSource -split '\r?\n' | ForEach-Object { $_.Trim() }) -join "`n"
Assert-Policy (Test-ClientSource $signSource) 'Expected pinned client URL, download and SHA-256 mismatch refusal before extraction'
foreach ($marker in @($downloadMarker, $verifyMarker, $comparisonMarker, $throwMarker, $extractMarker)) {
  Assert-Policy (-not (Test-ClientSource ($signSource.Replace($marker, '')))) "accepted missing step: $marker"
}
$wrongVersion = $signSource.Replace('$trustedSigningClientVersion/', '1.0.94/').Replace('$trustedSigningClientVersion.nupkg', '1.0.94.nupkg')
Assert-Policy (-not (Test-ClientSource $wrongVersion)) 'accepted a URL pinned independently of the client version'
$earlyExtraction = $signSource.Replace($verifyMarker, "$extractMarker`n$verifyMarker")
Assert-Policy (-not (Test-ClientSource $earlyExtraction)) 'accepted extraction before verification'
Write-Output 'PASS: trusted-signing-client-pinned-and-verified-before-extraction'
$names = @('WINDOWS_CERTIFICATE','WINDOWS_CERTIFICATE_PASSWORD','AZURE_TENANT_ID','AZURE_CLIENT_ID','AZURE_CLIENT_SECRET','AZURE_SIGNING_ENDPOINT','AZURE_SIGNING_ACCOUNT','AZURE_CERT_PROFILE')
function Clear-SigningFixtures { foreach ($name in $names) { [Environment]::SetEnvironmentVariable($name, $null) } }
function Invoke-Refusal([scriptblock] $Operation, [string] $Message) {
  $errorText = ''
  try { & $Operation | Out-Null } catch { $errorText = $_.Exception.Message }
  Assert-Policy ($errorText.Contains($Message)) "expected refusal: $Message; got: $errorText"
}
function global:cargo { $global:SigningFixtureCargoCalls++; throw 'FIXTURE_COMPILER_BOUNDARY' }
# The source preflight reads the real checkout; the fixture answers for its own commit, whose sha
# the version names, so the clean case reaches the mocked compiler instead of the preflight.
function global:git {
  param([Parameter(ValueFromRemainingArguments=$true)][object[]] $Arguments)
  $joined = ($Arguments | ForEach-Object { "$_" }) -join ' '
  if ($joined -match 'rev-parse HEAD$') { $global:LASTEXITCODE = 0; return ('a' * 40) }
  if ($joined -match 'status --porcelain$') { $global:LASTEXITCODE = 0; return '' }
  throw "the fixture must not run git: $joined"
}
function global:Invoke-WebRequest { throw 'fixture must not perform signing downloads' }
$global:SigningFixtureCargoCalls = 0
# The caller's own values, restored in `finally`: this script may run inside a developer's session.
$savedEnvironment = foreach ($name in (@('TEXTURECRAFT_VERSION', 'TEXTURECRAFT_BUILD_SHA', 'TEXTURECRAFT_BUILD_DATE') + $names)) {
  [pscustomobject]@{ Name = $name; Value = [Environment]::GetEnvironmentVariable($name) }
}
if (-not [IO.Path]::IsPathRooted($FixtureRoot)) { throw 'use an owned absolute FixtureRoot' }
$root = Join-Path $FixtureRoot ('signing-policy-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
$version = '0.23.1-nightly.20261121.12345.1.gaaaaaaaaaaaa'
$env:TEXTURECRAFT_VERSION = $version
# The identity the version names: the mocked HEAD and its run date.
$env:TEXTURECRAFT_BUILD_SHA = 'a' * 40
$env:TEXTURECRAFT_BUILD_DATE = '2026-11-21'
function Invoke-Build([switch] $BuildOnly) {
  $arguments = @{Arch='x64';Version=$version;Target='x86_64-pc-windows-msvc';TargetDir=$root;Dist=(Join-Path $root 'dist')}
  if ($BuildOnly) { $arguments.BuildOnly = $true }
  & (Join-Path $PackagingRoot 'nightly.ps1') @arguments
}
try {
  Clear-SigningFixtures
  Invoke-Refusal { Invoke-Build } 'requires -BuildOnly'
  Assert-Policy ($global:SigningFixtureCargoCalls -eq 0) 'default mode invoked Cargo'
  Write-Output 'PASS: explicit-build-phase-required'
  if ($PhaseGuardOnly) { return }

  foreach ($name in @('WINDOWS_CERTIFICATE','WINDOWS_CERTIFICATE_PASSWORD','AZURE_CLIENT_SECRET')) {
    Clear-SigningFixtures
    [Environment]::SetEnvironmentVariable($name, 'generated-fixture-not-a-secret')
    Invoke-Refusal { Invoke-Build -BuildOnly } 'Compilation must not receive signing credentials'
    Assert-Policy ($global:SigningFixtureCargoCalls -eq 0) 'key-bearing compilation reached Cargo'
  }
  Write-Output 'PASS: credentials-rejected-before-compilation'

  Clear-SigningFixtures
  Invoke-Refusal { Invoke-Build -BuildOnly } 'FIXTURE_COMPILER_BOUNDARY'
  Assert-Policy ($global:SigningFixtureCargoCalls -eq 1) 'clean compilation did not reach the mocked compiler boundary'
  Assert-Policy (-not (Test-Path (Join-Path $root 'dist'))) 'mocked compilation produced an artifact'
  Write-Output 'PASS: secret-free-build-reaches-only-mocked-boundary'

  Clear-SigningFixtures
  Invoke-Refusal { & $sign -Required -CheckOnly } 'Nightly signing is required'
  $env:AZURE_CLIENT_SECRET = 'generated-partial-fixture'
  Invoke-Refusal { & $sign -Required -CheckOnly } 'Nightly signing is required'
  Write-Output 'PASS: required-signer-refuses-missing-and-partial-configuration'

  Clear-SigningFixtures
  $env:WINDOWS_CERTIFICATE = 'generated-presence-fixture-not-a-certificate'
  & $sign -Required -CheckOnly
  Clear-SigningFixtures
  foreach ($name in $names | Where-Object { $_.StartsWith('AZURE_') }) { [Environment]::SetEnvironmentVariable($name, 'generated-presence-fixture') }
  & $sign -Required -CheckOnly
  Clear-SigningFixtures
  Write-Output 'PASS: supported-configuration-presence-without-signing'

  # Load the policy function without signing. These objects are not crypto evidence.
  . $sign -CheckOnly
  foreach ($value in @($null, [pscustomobject]@{Status='NotSigned';SignerCertificate='fixture'}, [pscustomobject]@{Status='HashMismatch';SignerCertificate='fixture'}, [pscustomobject]@{Status='Valid';SignerCertificate=$null})) {
    Invoke-Refusal { Assert-AuthenticodeSignature $value } 'valid Authenticode signature'
  }
  Assert-AuthenticodeSignature ([pscustomobject]@{Status='Valid';SignerCertificate='generated-public-certificate-placeholder'})
  Write-Output 'PASS: required-signature-policy-rejects-invalid-or-missing-signer'

  $file = Join-Path $root 'owned-sentinel.exe'
  [IO.File]::WriteAllText($file, 'generated sentinel, not a real executable')
  $before = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
  & $sign -Files $file
  Assert-Policy ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ceq $before) 'optional stable policy changed unsigned bytes'
  Write-Output 'PASS: stable-optional-policy-preserves-owned-bytes'
} finally {
  # Put back exactly what the caller had (an unset variable is restored as unset), and drop the
  # command mocks: a `function global:` binding outlives this script and outranks the real program.
  foreach ($entry in $savedEnvironment) { [Environment]::SetEnvironmentVariable($entry.Name, $entry.Value) }
  foreach ($mock in @('cargo', 'git', 'Invoke-WebRequest')) {
    Remove-Item -LiteralPath "function:global:$mock" -ErrorAction SilentlyContinue
  }
  Remove-Item -LiteralPath $root -Recurse -Force
}
