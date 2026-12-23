# Builds target\installer\Spoke.msix for the Microsoft Store. It is not signed, because the Store signs it.
$ErrorActionPreference = "Stop"

$root = Resolve-Path "$PSScriptRoot\..\.."
$target = "$root\target\store"
$layout = "$target\package"
$package = "$root\target\installer\Spoke.msix"

$kit = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" |
    Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $kit) { throw "Install the Windows SDK first." }
$makeappx = $kit.FullName
$makepri = Join-Path $kit.DirectoryName "makepri.exe"

function Invoke-Tool {
    $tool, $arguments = $args
    & $tool @arguments
    if ($LASTEXITCODE) { throw "$tool failed with exit code $LASTEXITCODE" }
}

# Trying out the package leaves hidden files here, which only -Force removes.
if (Test-Path $layout) { Remove-Item $layout -Recurse -Force }
New-Item -ItemType Directory "$layout\Images", (Split-Path $package) -Force | Out-Null

Push-Location $root
try {
    # Its own folder, so that this program never ends up in the ordinary installer.
    Invoke-Tool cargo build --release --locked -p spoke-win --features store --target-dir $target
    Invoke-Tool cargo run --release --locked -p spoke-core --example make_store_images --target-dir $target '--' "$layout\Images"
} finally {
    Pop-Location
}
Copy-Item "$target\release\spoke.exe" $layout

# The Store does not accept versions that start with 0, so Spoke 0.3.1 is 1.3.1.0 there.
$version = [version](Get-Item "$layout\spoke.exe").VersionInfo.ProductVersion
$storeVersion = "$($version.Major + 1).$($version.Minor).$($version.Build).0"
$manifest = (Get-Content "$PSScriptRoot\AppxManifest.xml" -Raw).Replace('Version="0.0.0.0"', "Version=`"$storeVersion`"")
Set-Content "$layout\AppxManifest.xml" $manifest -NoNewline

Invoke-Tool $makepri createconfig /cf "$target\priconfig.xml" /dq en-us /o | Out-Null
# Keeps every icon size in this one package instead of splitting them into separate ones.
$config = [xml](Get-Content "$target\priconfig.xml" -Raw)
$config.resources.RemoveChild($config.resources["packaging"]) | Out-Null
$config.Save("$target\priconfig.xml")
Invoke-Tool $makepri new /pr $layout /cf "$target\priconfig.xml" /mn "$layout\AppxManifest.xml" /of "$layout\resources.pri" /o | Out-Null
Invoke-Tool $makeappx pack /d $layout /p $package /o | Out-Null
Write-Output "$package (version $storeVersion)"
