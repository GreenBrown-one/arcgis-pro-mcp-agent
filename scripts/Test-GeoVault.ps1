[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$project = Join-Path $repo 'tests/ArcGISProAgent.GeoVault.Tests/ArcGISProAgent.GeoVault.Tests.csproj'
& dotnet run --project $project --configuration Release
if ($LASTEXITCODE -ne 0) { throw 'GeoVault security regression tests failed.' }
