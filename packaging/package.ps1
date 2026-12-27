# Run with PowerShell 7 after cargo build --release --locked.
param(
    [string]$Tag,
    [string]$Iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Get-Item -LiteralPath "$root\target\release\mugi.exe"
$version = $exe.VersionInfo.ProductVersion
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid mugi.exe version' }
if (!$Tag) { $Tag = "v$version" }
if ($Tag -cnotmatch '^v(\d+\.\d+\.\d+)(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?$' -or $Matches[1] -ne $version) {
    throw "Tag $Tag does not match the built version $version"
}
$dist = New-Item -ItemType Directory -Force -Path "$root\target\dist"
$name = "Mugi-$Tag-windows-x64"
$bootstrap = "$root\target\MicrosoftEdgeWebview2Setup.exe"
if (!(Test-Path -LiteralPath $bootstrap)) {
    Invoke-WebRequest 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $bootstrap -RetryIntervalSec 3 -MaximumRetryCount 3
}
$signature = Get-AuthenticodeSignature -LiteralPath $bootstrap
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '^CN=Microsoft Corporation,') {
    throw 'WebView2 bootstrapper signature verification failed'
}
& $Iscc /Q "/O$dist" "/F$name-Setup" "/DAppVersion=$($Tag.Substring(1))" "/DBaseVersion=$version" "$PSScriptRoot\mugi.iss"
if ($LASTEXITCODE) { throw "ISCC failed ($LASTEXITCODE)" }

# Package only the listed files. Never archive an existing application directory.
$temp = Join-Path $dist ([IO.Path]::GetRandomFileName())
$zip = [System.IO.Compression.ZipFile]::Open($temp, 'Create')
try {
    foreach ($path in @($exe.FullName, "$root\LICENSE", "$root\gumi\LICENSE-PawCursor", "$root\docs\LICENSE-OpenArc.txt",
        "$root\docs\LICENSE-ternlet.txt", "$root\docs\LICENSE-Quiet.txt", "$root\docs\Quiet-NOTICES.txt", "$root\assets\browsers\NOTICE.txt")) {
        [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $path, [IO.Path]::GetFileName($path))
    }
    [void]$zip.CreateEntry('Mugi.portable')
} finally {
    $zip.Dispose()
}
Move-Item -LiteralPath $temp -Destination "$dist\$name-Portable.zip" -Force
Get-Item -LiteralPath "$dist\$name-Setup.exe", "$dist\$name-Portable.zip"
