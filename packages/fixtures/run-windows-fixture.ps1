$ErrorActionPreference = 'Stop'

$compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (-not (Test-Path -LiteralPath $compiler)) {
    $compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework\v4.0.30319\csc.exe'
}
if (-not (Test-Path -LiteralPath $compiler)) {
    throw 'No se encontró el compilador C# del .NET Framework para generar la fixture.'
}

$outputDirectory = Join-Path ([System.IO.Path]::GetTempPath()) 'AresDive-FixtureApp'
New-Item -ItemType Directory -Path $outputDirectory -Force | Out-Null
$fixture = Join-Path $outputDirectory 'AresDiveFixture.exe'
$source = Join-Path $PSScriptRoot 'FixtureApp.Windows.cs'
& $compiler /nologo /target:winexe "/out:$fixture" /r:System.Windows.Forms.dll /r:System.Drawing.dll $source
if ($LASTEXITCODE -ne 0) {
    throw "No se pudo compilar FixtureApp. Código $LASTEXITCODE."
}

Start-Process -FilePath $fixture
