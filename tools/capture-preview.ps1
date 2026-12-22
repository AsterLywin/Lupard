param(
    [Parameter(Mandatory = $true)][string]$ExePath,
    [Parameter(Mandatory = $true)][string]$OutputPath
)

$fullOutput = [System.IO.Path]::GetFullPath($OutputPath)
$process = Start-Process -FilePath $ExePath -ArgumentList @("--preview-render", $fullOutput) -PassThru
$process.WaitForExit(60000) | Out-Null
if (-not (Test-Path $fullOutput)) {
    throw "Preview image was not created"
}
