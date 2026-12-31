param([ValidateSet('x64','arm64')][string]$Arch = 'x64')
$ErrorActionPreference = 'Stop'
$url = 'https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z'
$mpvHash = '9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5'
if ($Arch -eq 'arm64') {
    $url = $url.Replace('x86_64','aarch64')
    $mpvHash = '2d6c2be4386b90a7f93340df0382272b16769849e1002a055a85dbc7a31786d9'
}
Invoke-WebRequest $url -OutFile libmpv.7z -MaximumRetryCount 3
if ((Get-FileHash libmpv.7z -Algorithm SHA256).Hash -ne $mpvHash) { throw 'libmpv SHA-256 mismatch' }
New-Item -ItemType Directory -Path package
$url, $mpvHash | Set-Content package/mpv-distribution.txt
if (Get-Command 7z -ErrorAction SilentlyContinue) {
    7z e libmpv.7z libmpv-2.dll -opackage -y
} else {
    tar -xf libmpv.7z -C package libmpv-2.dll
}
if ($LASTEXITCODE -ne 0) { throw 'Cannot extract libmpv' }
$runtime = 'VulkanRT-X64-1.4.370.0-Components'
$vkOS = 'windows'
$vkDir = 'x64/'
$vkHash = 'c6da9e9a9cd77302e93fa4d1c5e1bbe7587abad80108d5dbebebe0d9ee9dd82f'
if ($Arch -eq 'arm64') {
    $runtime = $runtime.Replace('X64','ARM64')
    $vkOS = 'warm'
    $vkDir = ''
    $vkHash = '9bac3ce4cee2c0e2b867dcd801601eb33e21e1db1926dd7013fb7ec2d5880d3a'
}
Invoke-WebRequest "https://sdk.lunarg.com/sdk/download/1.4.370.0/$vkOS/$runtime.zip" -OutFile vk.zip -MaximumRetryCount 3
if ((Get-FileHash vk.zip -Algorithm SHA256).Hash -ne $vkHash) { throw 'Vulkan runtime SHA-256 mismatch' }
Expand-Archive vk.zip -DestinationPath vk
Copy-Item "vk/$runtime/${vkDir}vulkan-1.dll","vk/$runtime/VulkanRT-License.txt" -Destination package
$loader = [System.Runtime.InteropServices.NativeLibrary]::Load((Resolve-Path package/vulkan-1.dll).Path)
$dll = (Resolve-Path package/libmpv-2.dll).Path
$handle = [System.Runtime.InteropServices.NativeLibrary]::Load($dll)
foreach ($sym in 'create','client_api_version','initialize','set_option_string','set_property_string','get_property_string','command','free','error_string','terminate_destroy') {
  [void][System.Runtime.InteropServices.NativeLibrary]::GetExport($handle, "mpv_$sym")
}
[System.Runtime.InteropServices.NativeLibrary]::Free($handle)
[System.Runtime.InteropServices.NativeLibrary]::Free($loader)
$archive = 'ffmpeg-9.1-essentials_build'
$url = "https://github.com/GyanD/codexffmpeg/releases/download/9.1/$archive.zip"
$ffHash = 'b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd'
if ($Arch -eq 'arm64') {
    $archive = 'ffmpeg-n8.1.4-54-gc9f829d653-winarm64-gpl-8.1'
    $url = "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-12-31-12-43/$archive.zip"
    $ffHash = '1c51fd5650941ae4dbeaffd0c327ad82ce06e377ffc464ec7a04aee53a523743'
}
Invoke-WebRequest $url -OutFile ffmpeg.zip -MaximumRetryCount 3
if ((Get-FileHash ffmpeg.zip).Hash -ne $ffHash) { throw 'FFmpeg SHA-256 mismatch' }
Expand-Archive ffmpeg.zip -DestinationPath tools-ffmpeg
$root = "tools-ffmpeg/$archive"
Copy-Item "$root/LICENSE*" -Destination package/FFmpeg-LICENSE.txt
foreach ($tool in 'ffmpeg','ffprobe','ffplay') {
  Copy-Item "$root/bin/$tool.exe" -Destination package
  & "./package/$tool.exe" -version
  if ($LASTEXITCODE -ne 0) { throw "$tool failed" }
}
$url | Set-Content package/FFmpeg-distribution.txt
