$ErrorActionPreference = 'Stop'
$vs = 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools'
$msbuild = "$vs\MSBuild\Current\Bin\MSBuild.exe"
$dumpbin = Get-ChildItem "$vs\VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe" |
	Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
$platforms = 'Win32','x64'
$oldTemp, $oldTmp = $env:TEMP, $env:TMP
Push-Location $PSScriptRoot
try {
	$env:TEMP = $env:TMP = (New-Item -Force -ItemType Directory build\tmp).FullName
	$jobs = [ordered]@{}
	foreach ($p in $platforms) {
		foreach ($project in 'foo_folder_tags','tests') {
			$id = "$p-$project"
			$start = [Diagnostics.ProcessStartInfo]::new($msbuild, "$project.vcxproj /nologo /noconlog /flp:logfile=build\$id.log;verbosity=minimal /p:Configuration=Release /p:Platform=$p")
			$start.WorkingDirectory = $PSScriptRoot
			$start.UseShellExecute = $false
			$start.CreateNoWindow = $true
			$jobs[$id] = [Diagnostics.Process]::Start($start)
		}
	}
	foreach ($job in $jobs.Values) { $job.WaitForExit() }
	foreach ($id in $jobs.Keys) {
		if ($jobs[$id].ExitCode -ne 0) {
			Get-Content "build\$id.log" -Tail 40
			throw "$id build failed"
		}
	}
	foreach ($p in $platforms) {
		& ".\build\$p\tests.exe" '..\foldertags\tests\cases.json'
		if ($LASTEXITCODE) { throw "$p tests failed" }
		$dll = "build\$p\foo_folder_tags.dll"
		$exports = & $dumpbin /exports $dll
		if ($LASTEXITCODE -or !($exports -match '\sfoobar2000_get_interface\s*$')) { throw "$p export missing" }
		Write-Host "$p verified foobar2000_get_interface"
	}
	Add-Type -AssemblyName System.IO.Compression.FileSystem
	$package = "$PSScriptRoot\build\foo_folder_tags.fb2k-component"
	if (Test-Path -LiteralPath $package) { Remove-Item -LiteralPath $package }
	$zip = [IO.Compression.ZipFile]::Open($package, 'Create')
	try {
		foreach ($p in $platforms) {
			$name = if ($p -eq 'Win32') { 'foo_folder_tags.dll' } else { 'x64/foo_folder_tags.dll' }
			[void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, "$PSScriptRoot\build\$p\foo_folder_tags.dll", $name)
		}
	} finally { $zip.Dispose() }
	Write-Host $package
} finally {
	$env:TEMP, $env:TMP = $oldTemp, $oldTmp
	Pop-Location
}
