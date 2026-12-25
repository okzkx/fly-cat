[CmdletBinding()]
param(
  [string[]]$Target = @('all'),
  [switch]$Force,
  [switch]$CheckOnly
)

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$cachePath = Join-Path $repoRoot 'target\.incremental-build-cache.json'
$cacheVersion = 1

function Normalize-TargetList([string[]]$RawTargets) {
  $valid = @('ui', 'agy', 'mcp', 'desktop')
  $expanded = New-Object System.Collections.Generic.List[string]
  foreach ($item in $RawTargets) {
    if ([string]::IsNullOrWhiteSpace($item)) { continue }
    foreach ($part in ($item -split ',')) {
      $key = $part.Trim().ToLowerInvariant()
      if ([string]::IsNullOrEmpty($key)) { continue }
      if ($key -eq 'all') {
        foreach ($v in $valid) {
          if (-not $expanded.Contains($v)) { $expanded.Add($v) }
        }
      } elseif ($valid -contains $key) {
        if (-not $expanded.Contains($key)) { $expanded.Add($key) }
      } else {
        throw "不支持的构建目标：$key（可选：all, ui, agy, mcp, desktop）"
      }
    }
  }
  if ($expanded.Count -eq 0) {
    foreach ($v in $valid) { $expanded.Add($v) }
  }
  # 严格按依赖顺序排列：ui（清空 dist） -> agy（单文件） -> mcp（纯 Rust） -> desktop（内嵌 dist）
  $ordered = New-Object System.Collections.Generic.List[string]
  foreach ($v in $valid) {
    if ($expanded.Contains($v)) { $ordered.Add($v) }
  }
  return $ordered
}

function Collect-FilesRecursive([string]$BaseDir, [string[]]$ExcludeDirNames) {
  $result = New-Object System.Collections.Generic.List[string]
  if (-not (Test-Path -LiteralPath $BaseDir)) {
    return $result
  }
  $stack = New-Object System.Collections.Generic.Stack[string]
  $stack.Push($BaseDir)
  while ($stack.Count -gt 0) {
    $dir = $stack.Pop()
    try {
      foreach ($sub in [System.IO.Directory]::GetDirectories($dir)) {
        $name = [System.IO.Path]::GetFileName($sub)
        if ($ExcludeDirNames -contains $name) { continue }
        $stack.Push($sub)
      }
      foreach ($file in [System.IO.Directory]::GetFiles($dir)) {
        $result.Add($file)
      }
    } catch {
      throw "扫描目录失败：$dir ($($_.Exception.Message))"
    }
  }
  return $result
}

function Compute-TreeFingerprint([string]$RootDir, [string[]]$RelFiles, [string[]]$RelDirs, [string[]]$ExcludeDirNames, [string[]]$ExtraTokens) {
  $allFiles = New-Object System.Collections.Generic.List[string]
  foreach ($rf in $RelFiles) {
    $full = Join-Path $RootDir $rf
    if (Test-Path -LiteralPath $full -PathType Leaf) {
      $allFiles.Add($full)
    }
  }
  foreach ($rd in $RelDirs) {
    $fullDir = Join-Path $RootDir $rd
    $found = Collect-FilesRecursive -BaseDir $fullDir -ExcludeDirNames $ExcludeDirNames
    foreach ($f in $found) { $allFiles.Add($f) }
  }

  $rootPrefix = $RootDir.TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar
  $sortedPairs = $allFiles | ForEach-Object {
    $rel = $_
    if ($rel.StartsWith($rootPrefix, [System.StringComparison]::OrdinalIgnoreCase)) {
      $rel = $rel.Substring($rootPrefix.Length)
    }
    $rel = $rel.Replace('\', '/')
    [pscustomobject]@{ Rel = $rel; Full = $_ }
  } | Sort-Object -Property Rel -Unique

  $sha = [System.Security.Cryptography.SHA256]::Create()
  $utf8 = [System.Text.UTF8Encoding]::new($false)
  try {
    $headerBytes = $utf8.GetBytes("fds-inc-v$cacheVersion`n")
    [void]$sha.TransformBlock($headerBytes, 0, $headerBytes.Length, $null, 0)

    foreach ($tok in $ExtraTokens) {
      if (-not [string]::IsNullOrEmpty($tok)) {
        $tb = $utf8.GetBytes("TOK:$tok`n")
        [void]$sha.TransformBlock($tb, 0, $tb.Length, $null, 0)
      }
    }

    foreach ($pair in $sortedPairs) {
      $pathBytes = $utf8.GetBytes("FILE:$($pair.Rel)`0")
      [void]$sha.TransformBlock($pathBytes, 0, $pathBytes.Length, $null, 0)
      $contentBytes = [System.IO.File]::ReadAllBytes($pair.Full)
      if ($contentBytes.Length -gt 0) {
        [void]$sha.TransformBlock($contentBytes, 0, $contentBytes.Length, $null, 0)
      }
      $sep = [byte[]]@(0x0A)
      [void]$sha.TransformBlock($sep, 0, 1, $null, 0)
    }

    [void]$sha.TransformFinalBlock([byte[]]@(), 0, 0)
    return ([System.BitConverter]::ToString($sha.Hash) -replace '-', '').ToLowerInvariant()
  } finally {
    $sha.Dispose()
  }
}

function Load-BuildCache([string]$Path) {
  $map = @{}
  if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
    return $map
  }
  try {
    $raw = Get-Content -LiteralPath $Path -Raw -Encoding UTF8
    $obj = $raw | ConvertFrom-Json
    if ($null -ne $obj -and $obj.version -eq $cacheVersion -and $null -ne $obj.targets) {
      foreach ($prop in $obj.targets.PSObject.Properties) {
        $map[$prop.Name] = [string]$prop.Value.hash
      }
    }
  } catch {
    Write-Warning "[增量构建] 缓存文件损坏，将重建指纹缓存：$Path"
  }
  return $map
}

function Save-BuildCache([string]$Path, [hashtable]$Map) {
  $dir = Split-Path -Parent $Path
  if (-not (Test-Path -LiteralPath $dir)) {
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
  }
  $targetsObj = [ordered]@{}
  foreach ($k in ($Map.Keys | Sort-Object)) {
    $targetsObj[$k] = [ordered]@{
      hash    = $Map[$k]
      builtAt = (Get-Date).ToString('yyyy-MM-ddTHH:mm:ssK')
    }
  }
  $payload = [ordered]@{
    version = $cacheVersion
    targets = $targetsObj
  }
  $json = ConvertTo-Json -InputObject $payload -Depth 5
  [System.IO.File]::WriteAllText($Path, $json + "`r`n", [System.Text.UTF8Encoding]::new($false))
}

function Test-FileLocked([string]$FilePath) {
  if (-not (Test-Path -LiteralPath $FilePath -PathType Leaf)) {
    return $false
  }
  try {
    $fs = [System.IO.File]::Open($FilePath, [System.IO.FileMode]::Open, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None)
    $fs.Close()
    $fs.Dispose()
    return $false
  } catch {
    return $true
  }
}

function Cleanup-StaleOldBinaries([string]$ReleaseDir, [string]$ExeName) {
  if (-not (Test-Path -LiteralPath $ReleaseDir)) { return }
  $pattern = "$ExeName.old*"
  $items = Get-ChildItem -LiteralPath $ReleaseDir -Filter $pattern -File -ErrorAction SilentlyContinue
  foreach ($it in $items) {
    try {
      Remove-Item -LiteralPath $it.FullName -Force -ErrorAction Stop
    } catch {
      # 旧进程仍在占用时静默跳过，待下次构建再清理
    }
  }
}

function Evacuate-LockedExecutable([string]$ExePath) {
  $releaseDir = Split-Path -Parent $ExePath
  $exeName = Split-Path -Leaf $ExePath
  Cleanup-StaleOldBinaries -ReleaseDir $releaseDir -ExeName $exeName
  if (-not (Test-FileLocked -FilePath $ExePath)) {
    return $null
  }
  $stamp = (Get-Date).ToString('yyyyMMdd-HHmmss')
  $oldPath = "$ExePath.old.$stamp"
  Move-Item -LiteralPath $ExePath -Destination $oldPath -Force
  Write-Host "[增量构建] 检测到 $exeName 正在运行，已无痛改名避让为 $(Split-Path -Leaf $oldPath)（不关闭现有窗口/会话，新版本将在下次重开后生效）。"
  return $oldPath
}

function Test-OutputReady([string]$TargetName) {
  switch ($TargetName) {
    'ui' {
      $p = Join-Path $repoRoot 'dist\index.html'
      return (Test-Path -LiteralPath $p -PathType Leaf) -and ((Get-Item -LiteralPath $p).Length -gt 0)
    }
    'agy' {
      $p = Join-Path $repoRoot 'dist\agy-app.html'
      if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { return $false }
      $len = (Get-Item -LiteralPath $p).Length
      return ($len -gt 0 -and $len -lt 10485760)
    }
    'mcp' {
      $p = Join-Path $repoRoot 'target\release\feishu-docs-sync-mcp.exe'
      return (Test-Path -LiteralPath $p -PathType Leaf) -and ((Get-Item -LiteralPath $p).Length -gt 0)
    }
    'desktop' {
      $p = Join-Path $repoRoot 'target\release\feishu-docs-sync.exe'
      return (Test-Path -LiteralPath $p -PathType Leaf) -and ((Get-Item -LiteralPath $p).Length -gt 0)
    }
    default { return $false }
  }
}

function Get-OutputDisplayInfo([string]$TargetName) {
  $rel = switch ($TargetName) {
    'ui'      { 'dist\index.html' }
    'agy'     { 'dist\agy-app.html' }
    'mcp'     { 'target\release\feishu-docs-sync-mcp.exe' }
    'desktop' { 'target\release\feishu-docs-sync.exe' }
  }
  $full = Join-Path $repoRoot $rel
  if (Test-Path -LiteralPath $full -PathType Leaf) {
    $bytes = (Get-Item -LiteralPath $full).Length
    if ($bytes -ge 1MB) {
      return ("{0} ({1:N2} MiB)" -f $rel, ($bytes / 1MB))
    }
    return ("{0} ({1:N2} KiB)" -f $rel, ($bytes / 1KB))
  }
  return "$rel (缺失)"
}

function Compute-TargetFingerprint([string]$TargetName) {
  switch ($TargetName) {
    'ui' {
      return Compute-TreeFingerprint -RootDir $repoRoot `
        -RelFiles @('package.json', 'package-lock.json', 'tsconfig.json', 'vite.config.ts') `
        -RelDirs @('ui') `
        -ExcludeDirNames @('node_modules', 'dist', '.git') `
        -ExtraTokens @('lane:ui')
    }
    'agy' {
      return Compute-TreeFingerprint -RootDir $repoRoot `
        -RelFiles @('package.json', 'package-lock.json', 'tsconfig.json', 'vite.agy.config.ts') `
        -RelDirs @('ui') `
        -ExcludeDirNames @('node_modules', 'dist', '.git') `
        -ExtraTokens @('lane:agy')
    }
    'mcp' {
      return Compute-TreeFingerprint -RootDir $repoRoot `
        -RelFiles @('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml') `
        -RelDirs @('src') `
        -ExcludeDirNames @('target', '.git') `
        -ExtraTokens @('lane:mcp', 'profile:release')
    }
    'desktop' {
      $distTokens = @('lane:desktop', 'profile:release', 'features:custom-protocol')
      $distIndex = Join-Path $repoRoot 'dist\index.html'
      if (Test-Path -LiteralPath $distIndex -PathType Leaf) {
        $distHash = Compute-TreeFingerprint -RootDir $repoRoot `
          -RelFiles @('dist\index.html') `
          -RelDirs @('dist\assets') `
          -ExcludeDirNames @() `
          -ExtraTokens @('embedded-dist')
        $distTokens += "dist:$distHash"
      } else {
        $distTokens += 'dist:missing'
      }
      return Compute-TreeFingerprint -RootDir $repoRoot `
        -RelFiles @('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml') `
        -RelDirs @('src', 'src-tauri') `
        -ExcludeDirNames @('target', 'target-e2e', 'gen', '.git') `
        -ExtraTokens $distTokens
    }
  }
}

$totalWatch = [System.Diagnostics.Stopwatch]::StartNew()
$targets = Normalize-TargetList -RawTargets $Target

# desktop 依赖内嵌的 dist/index.html；若请求了 desktop 且未包含 ui，自动前置检查 ui
if ($targets.Contains('desktop') -and -not $targets.Contains('ui')) {
  $targets.Insert(0, 'ui')
}

$cache = Load-BuildCache -Path $cachePath
$hadAgyBeforeUi = Test-OutputReady -TargetName 'agy'
$summaryRows = New-Object System.Collections.Generic.List[object]

Write-Host "[增量构建] 仓库：$repoRoot"
Write-Host "[增量构建] 目标：$($targets -join ', ') | 强制重编：$Force | 仅检查：$CheckOnly"

Push-Location $repoRoot
try {
  foreach ($t in $targets) {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $fp = Compute-TargetFingerprint -TargetName $t
    $cachedFp = if ($cache.ContainsKey($t)) { $cache[$t] } else { '' }
    $outReady = Test-OutputReady -TargetName $t

    $reason = ''
    $needsBuild = $false
    if ($Force) {
      $needsBuild = $true
      $reason = '强制重编(-Force)'
    } elseif (-not $outReady) {
      $needsBuild = $true
      $reason = '产物缺失'
    } elseif ($fp -ne $cachedFp) {
      $needsBuild = $true
      $reason = if ([string]::IsNullOrEmpty($cachedFp)) { '首次建立指纹' } else { '输入源码/配置已改动' }
    }

    if (-not $needsBuild) {
      $sw.Stop()
      Write-Host ("[增量构建] [跳过] {0,-7} 无改动（{1:N2}s）-> {2}" -f $t, $sw.Elapsed.TotalSeconds, (Get-OutputDisplayInfo $t))
      $summaryRows.Add([pscustomobject]@{ Target = $t; Action = '跳过(无改动)'; Seconds = [math]::Round($sw.Elapsed.TotalSeconds, 2); Output = (Get-OutputDisplayInfo $t) })
      continue
    }

    if ($CheckOnly) {
      $sw.Stop()
      Write-Host ("[增量构建] [待编] {0,-7} {1}（{2:N2}s）" -f $t, $reason, $sw.Elapsed.TotalSeconds)
      $summaryRows.Add([pscustomobject]@{ Target = $t; Action = "待重编($reason)"; Seconds = [math]::Round($sw.Elapsed.TotalSeconds, 2); Output = (Get-OutputDisplayInfo $t) })
      continue
    }

    Write-Host ("[增量构建] [编译] {0,-7} 原因：{1}..." -f $t, $reason)
    switch ($t) {
      'ui' {
        # vite.config.ts 开启了 emptyOutDir，若本次未包含 agy 且之前已有 dist/agy-app.html，先暂存避免破坏插件面板
        $agyBackup = $null
        $agyPath = Join-Path $repoRoot 'dist\agy-app.html'
        if ($hadAgyBeforeUi -and -not $targets.Contains('agy') -and (Test-Path -LiteralPath $agyPath -PathType Leaf)) {
          $agyBackup = Join-Path $env:TEMP ("fds-agy-backup-{0}.html" -f [System.Guid]::NewGuid().ToString('N'))
          Copy-Item -LiteralPath $agyPath -Destination $agyBackup -Force
        }
        try {
          npm run build
          if ($LASTEXITCODE -ne 0) { throw "npm run build 失败（exit=$LASTEXITCODE）" }
        } finally {
          if ($null -ne $agyBackup -and (Test-Path -LiteralPath $agyBackup -PathType Leaf)) {
            if (-not (Test-Path -LiteralPath $agyPath -PathType Leaf)) {
              Copy-Item -LiteralPath $agyBackup -Destination $agyPath -Force
            }
            Remove-Item -LiteralPath $agyBackup -Force -ErrorAction SilentlyContinue
          }
        }
      }
      'agy' {
        npm run build:agy
        if ($LASTEXITCODE -ne 0) { throw "npm run build:agy 失败（exit=$LASTEXITCODE）" }
      }
      'mcp' {
        $exePath = Join-Path $repoRoot 'target\release\feishu-docs-sync-mcp.exe'
        [void](Evacuate-LockedExecutable -ExePath $exePath)
        cargo build --release --bin feishu-docs-sync-mcp
        if ($LASTEXITCODE -ne 0) { throw "cargo build --release --bin feishu-docs-sync-mcp 失败（exit=$LASTEXITCODE）" }
      }
      'desktop' {
        $exePath = Join-Path $repoRoot 'target\release\feishu-docs-sync.exe'
        [void](Evacuate-LockedExecutable -ExePath $exePath)
        cargo build --release -p feishu-docs-sync-desktop --features custom-protocol
        if ($LASTEXITCODE -ne 0) { throw "cargo build --release -p feishu-docs-sync-desktop --features custom-protocol 失败（exit=$LASTEXITCODE）" }
      }
    }

    if (-not (Test-OutputReady -TargetName $t)) {
      throw "构建完成后产物校验未通过：$t"
    }

    $cache[$t] = $fp
    Save-BuildCache -Path $cachePath -Map $cache
    $sw.Stop()
    Write-Host ("[增量构建] [完成] {0,-7} 耗时 {1:N2}s -> {2}" -f $t, $sw.Elapsed.TotalSeconds, (Get-OutputDisplayInfo $t))
    $summaryRows.Add([pscustomobject]@{ Target = $t; Action = "已重编($reason)"; Seconds = [math]::Round($sw.Elapsed.TotalSeconds, 2); Output = (Get-OutputDisplayInfo $t) })
  }
} finally {
  Pop-Location
}

$totalWatch.Stop()
Write-Host ""
Write-Host ("[增量构建] 全部完成，总耗时 {0:N2}s：" -f $totalWatch.Elapsed.TotalSeconds)
$summaryRows | Format-Table -AutoSize | Out-String | Write-Host
