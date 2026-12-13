# Embedded installer. The elevated loader verifies these exact script bytes before execution.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$WubiUtf8 = [Text.UTF8Encoding]::new($false)
# A process launched from PowerShell 7 can inherit its incompatible module path.
$env:PSModulePath = [IO.Path]::Combine($PSHOME,'Modules')
$WubiSections = [Security.AccessControl.AccessControlSections]'Access,Owner,Group'
function Hash-Bytes([byte[]]$bytes) {
    $hasher = [Security.Cryptography.SHA256]::Create()
    try { return ([BitConverter]::ToString($hasher.ComputeHash($bytes))).Replace('-','').ToLowerInvariant() } finally { $hasher.Dispose() }
}
function Hash-File([string]$path) { return Hash-Bytes ([IO.File]::ReadAllBytes($path)) }
function Same-Acl([string]$expected,[string]$actual) {
    $old=[Security.AccessControl.RawSecurityDescriptor]::new($expected)
    $new=[Security.AccessControl.RawSecurityDescriptor]::new($actual)
    $a=New-Object byte[] $old.DiscretionaryAcl.BinaryLength
    $b=New-Object byte[] $new.DiscretionaryAcl.BinaryLength
    $old.DiscretionaryAcl.GetBinaryForm($a,0);$new.DiscretionaryAcl.GetBinaryForm($b,0)
    $protected=[Security.AccessControl.ControlFlags]::DiscretionaryAclProtected
    # Windows may add the bookkeeping AUTO_INHERITED flag on Set-Acl. Owner,
    # group, inheritance protection and every ACE must remain identical.
    return ($old.Owner.Value -eq $new.Owner.Value -and $old.Group.Value -eq $new.Group.Value -and ($old.ControlFlags -band $protected) -eq ($new.ControlFlags -band $protected) -and (Hash-Bytes $a) -eq (Hash-Bytes $b))
}
function No-Links([string]$path) {
    $cursor = [IO.Path]::GetFullPath($path)
    while ($cursor) {
        if ([IO.File]::Exists($cursor) -or [IO.Directory]::Exists($cursor)) {
            if (([IO.File]::GetAttributes($cursor) -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw "拒绝链接路径：$cursor" }
        }
        $parent = [IO.Directory]::GetParent($cursor)
        if ($null -eq $parent) { break }; $cursor = $parent.FullName
    }
}
function Save-Json([string]$path, $value) {
    $temporary = $path + '.' + [guid]::NewGuid().ToString() + '.tmp'
    $bytes = $WubiUtf8.GetBytes(($value | ConvertTo-Json -Depth 20))
    $stream = [IO.FileStream]::new($temporary,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
    try { $stream.Write($bytes,0,$bytes.Length); $stream.Flush($true) } finally { $stream.Dispose() }
    if ([IO.File]::Exists($path)) { [IO.File]::Replace($temporary,$path,[NullString]::Value) } else { [IO.File]::Move($temporary,$path) }
}
function Put-Target([string]$path,[byte[]]$bytes,[string[]]$allowed,[string]$sddl) {
    No-Links $path
    $original = [Security.AccessControl.FileSecurity]::new()
    $original.SetSecurityDescriptorSddlForm($sddl,$WubiSections)
    $stream = $null; $aclChanged=$false
    try {
        try { $stream = [IO.FileStream]::new($path,[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None) }
        catch [UnauthorizedAccessException] {
            if ($path -in $userTargets) { throw '用户短语文件无法写入，请确认当前用户和文件占用状态' }
            $identity = [Security.Principal.WindowsIdentity]::GetCurrent().User
            $owner = Get-Acl -LiteralPath $path
            $owner.SetOwner($identity)
            $aclChanged=$true
            [IO.File]::SetAccessControl($path,$owner)
            $temporaryAcl = [Security.AccessControl.FileSecurity]::new()
            $temporaryAcl.SetOwner($identity)
            $temporaryAcl.SetAccessRuleProtection($true,$false)
            $rule = [Security.AccessControl.FileSystemAccessRule]::new($identity,[Security.AccessControl.FileSystemRights]::FullControl,[Security.AccessControl.AccessControlType]::Allow)
            $temporaryAcl.AddAccessRule($rule)
            [IO.File]::SetAccessControl($path,$temporaryAcl)
            $stream = [IO.FileStream]::new($path,[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
        }
        $old = New-Object byte[] ([int]$stream.Length)
        $offset=0
        while ($offset -lt $old.Length) { $read=$stream.Read($old,$offset,$old.Length-$offset); if ($read -eq 0) {throw '目标读取截断'}; $offset += $read }
        if ((Hash-Bytes $old) -notin $allowed) { throw "目标已被其他程序修改：$path" }
        $stream.Position=0; $stream.Write($bytes,0,$bytes.Length); $stream.SetLength($bytes.Length); $stream.Flush($true)
        $stream.Position=0; $check=New-Object byte[] $bytes.Length; $offset=0
        while ($offset -lt $check.Length) { $read=$stream.Read($check,$offset,$check.Length-$offset); if ($read -eq 0) {throw '写后校验截断'}; $offset += $read }
        if ((Hash-Bytes $check) -ne (Hash-Bytes $bytes)) {throw '目标写后校验失败'}
    } finally {
        if ($null -ne $stream) { $stream.Dispose() }
        if ($aclChanged) {[IO.File]::SetAccessControl($path,$original)}
        $restored=(Get-Acl -LiteralPath $path).GetSecurityDescriptorSddlForm($WubiSections)
        if (!(Same-Acl $sddl $restored)) {throw "目标权限恢复未通过：$path"}
    }
}
function Enable-Privileges {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class WubiLexPrivilege {
 [StructLayout(LayoutKind.Sequential)] struct Luid { public uint Low; public int High; }
 [StructLayout(LayoutKind.Sequential)] struct TokenPrivilege { public uint Count; public Luid Luid; public uint Attributes; }
 [DllImport("advapi32.dll",SetLastError=true)] static extern bool OpenProcessToken(IntPtr p,uint a,out IntPtr t);
 [DllImport("advapi32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool LookupPrivilegeValue(string s,string n,out Luid l);
 [DllImport("advapi32.dll",SetLastError=true)] static extern bool AdjustTokenPrivileges(IntPtr t,bool d,ref TokenPrivilege n,uint l,IntPtr p,IntPtr r);
 [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
 [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
 public static void Enable(string name) {
  IntPtr token; Luid luid;
  if(!OpenProcessToken(GetCurrentProcess(),0x28,out token)) throw new System.ComponentModel.Win32Exception();
  try {
   if(!LookupPrivilegeValue(null,name,out luid)) throw new System.ComponentModel.Win32Exception();
   var value=new TokenPrivilege {Count=1,Luid=luid,Attributes=2};
   if(!AdjustTokenPrivileges(token,false,ref value,0,IntPtr.Zero,IntPtr.Zero) || Marshal.GetLastWin32Error()!=0) throw new System.ComponentModel.Win32Exception();
  } finally {CloseHandle(token);}
 }
}
'@
    [WubiLexPrivilege]::Enable('SeTakeOwnershipPrivilege')
    [WubiLexPrivilege]::Enable('SeRestorePrivilege')
}
$mutex=$null; $locked=$false; $changed=@(); $originals=@(); $journal=$null
try {
    No-Links $WubiRoot; No-Links $WubiPlanPath
    $planBytes=[IO.File]::ReadAllBytes($WubiPlanPath)
    if ((Hash-Bytes $planBytes) -ne $WubiPlanHash) {throw '安装计划已改变，请重新预览'}
    $plan=$WubiUtf8.GetString($planBytes) | ConvertFrom-Json
    $id=[guid]::Parse($plan.id).ToString()
    $base=[IO.Path]::Combine($WubiRoot,'installation-sandbox',$id)
    if ($WubiPlanPath -ne [IO.Path]::Combine($base,'plan.json') -or $plan.version -notin @(1,2) -or $plan.real_installation) {throw '安装计划路径/版本无效'}
    if ($plan.phrase_review_required -and $WubiOperation -eq 'install') {throw '候选含需要短语转换的编码；请先明确排除并重新预览'}
    if (@($plan.targets).Count -eq 0) {throw '没有系统安装目标'}
    $win=[Environment]::GetFolderPath('Windows')
    if ($WubiTestRoot) {
        if ($WubiTestRoot -ne [IO.Path]::Combine($WubiRoot,'test-system')) {throw '测试根目录无效'}
        $allowedTargets=@([IO.Path]::Combine($WubiTestRoot,'ChsWubi.lex'),[IO.Path]::Combine($WubiTestRoot,'ChsWubiNew.lex'))
    } else {
        if ($WubiRoot -eq $win -or $WubiRoot.StartsWith($win+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)) {throw '工作目录不能在 Windows 目录内'}
        $allowedTargets=@(); foreach ($dir in @('InputMethod\CHS','System32\InputMethod\CHS','SysWOW64\InputMethod\CHS')) { foreach ($name in @('ChsWubi.lex','ChsWubiNew.lex')) { $allowedTargets += [IO.Path]::Combine($win,$dir,$name) } }
        $principal=[Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
        if (!$principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {throw '系统安装需要管理员授权'}
    }
    $phraseDir = if ($WubiTestRoot) { $WubiTestRoot } else { [IO.Path]::Combine([Environment]::GetFolderPath('ApplicationData'),'Microsoft\InputMethod\Chs') }
    $userTargets=@([IO.Path]::Combine($phraseDir,'ChsWubiEUDPv1.lex'),[IO.Path]::Combine($phraseDir,'ChsWubiEUDPv2.lex'))
    $firstPhrase=@($plan.targets).Count
    $phraseBytes=$null
    if ($plan.version -eq 2 -and $null -ne $plan.phrases) {
        $firstPhrase=[int]$plan.phrases.first_target
        if ($firstPhrase -le 0 -or $firstPhrase -ge @($plan.targets).Count -or $plan.phrases.candidate -ne "installation-sandbox/$id/phrases.lex") {throw '短语分库范围或路径无效'}
        if ($WubiOperation -eq 'install') {
            $phrasePath=[IO.Path]::Combine($base,'phrases.lex')
            No-Links $phrasePath
            $phraseBytes=[IO.File]::ReadAllBytes($phrasePath)
            if ((Hash-Bytes $phraseBytes) -ne $plan.phrases.sha256) {throw '短语候选已改变'}
        }
    }
    $mutex=[Threading.Mutex]::new($false, $(if ($WubiTestRoot) {'Local\WubiLexTest-'+$id} else {'Global\WubiLexRustSystemInstall'}))
    try { $locked=$mutex.WaitOne(0) } catch [Threading.AbandonedMutexException] { $locked=$true }
    if (!$locked) {throw '另一个系统安装/恢复操作正在执行'}
    $candidatePath=[IO.Path]::Combine($base,'candidate.lex')
    if ($plan.candidate -ne "installation-sandbox/$id/candidate.lex") {throw '候选路径无效'}
    $candidate=$null
    if ($WubiOperation -eq 'install') {
        No-Links $candidatePath
        $candidate=[IO.File]::ReadAllBytes($candidatePath)
        if ((Hash-Bytes $candidate) -ne $plan.candidate_sha256) {throw '候选文件已改变'}
    }
    $journalPath=[IO.Path]::Combine($base,'system-journal.json')
    No-Links $journalPath
    $seen=@{}; $index=0; $expectedHashes=@()
    foreach ($target in $plan.targets) {
        $path=[IO.Path]::GetFullPath($target.source)
        if ($index -lt $firstPhrase) {
            $validTarget=$path -in $allowedTargets
            $expectedHashes += $plan.candidate_sha256
        } else {
            $validTarget=$path -in $userTargets
            $expectedHashes += $plan.phrases.sha256
        }
        if (!$validTarget -or $path -ne $target.source -or $seen.ContainsKey($path)) {throw "拒绝非系统目标或重复目标：$path"}; $seen[$path]=$true
        No-Links $path
        $snapshot=[IO.Path]::Combine($base,'original',"$index.lex")
        if ($target.snapshot -ne "installation-sandbox/$id/original/$index.lex") {throw '备份路径无效'}
        No-Links $snapshot
        $bytes=[IO.File]::ReadAllBytes($snapshot)
        if ((Hash-Bytes $bytes) -ne $target.sha256) {throw '原件备份已改变'}
        $originals += ,$bytes
        $index++
    }
    if ($WubiOperation -eq 'install') {
        if ([IO.File]::Exists($journalPath)) {throw '此计划已开始过安装；请先使用还原，不要重复安装'}
        $acl=@(); foreach ($target in $plan.targets) {
            if ((Hash-File $target.source) -ne $target.sha256) {throw '系统目标与预览不一致，请重新预览'}
            $acl += (Get-Acl -LiteralPath $target.source).GetSecurityDescriptorSddlForm($WubiSections)
        }
        $journal=@{plan_hash=$WubiPlanHash;phase='prepared';acl=$acl;candidate_hash=$plan.candidate_sha256;targets=@($plan.targets | ForEach-Object {$_.source})}
        Save-Json $journalPath $journal
    } elseif ($WubiOperation -eq 'restore') {
        $journal=[IO.File]::ReadAllText($journalPath,$WubiUtf8) | ConvertFrom-Json
        if ($journal.plan_hash -ne $WubiPlanHash -or $journal.candidate_hash -ne $plan.candidate_sha256 -or @($journal.acl).Count -ne @($plan.targets).Count) {throw '安装恢复日志不匹配'}
        for ($i=0;$i -lt @($plan.targets).Count;$i++) {
            if ($journal.targets[$i] -ne $plan.targets[$i].source) {throw '恢复目标不匹配'}
            if ((Hash-File $plan.targets[$i].source) -notin @($plan.targets[$i].sha256,$expectedHashes[$i])) {throw '系统目标发生外部变化；拒绝覆盖并保留备份'}
        }
    } else {throw '未知安装操作'}
    if (!$WubiTestRoot) {Enable-Privileges}
    for ($i=0;$i -lt @($plan.targets).Count;$i++) {
        $target=$plan.targets[$i]; $changed += $i
        if ($WubiOperation -eq 'install') {
            if ($i -lt $firstPhrase) { $payload=$candidate } else { $payload=$phraseBytes }
            Put-Target $target.source $payload @($target.sha256) $journal.acl[$i]
        }
        else { Put-Target $target.source $originals[$i] @($target.sha256,$expectedHashes[$i]) $journal.acl[$i] }
        if ($WubiFaultAfter -eq $i+1) {throw '测试：在目标写入后模拟失败'}
    }
    $journal.phase=$(if ($WubiOperation -eq 'install') {'installed'} else {'restored'})
    Save-Json $journalPath $journal
    Save-Json $WubiReportPath @{success=$true;operation=$WubiOperation;targets=@($plan.targets).Count;real_installation=(!$WubiTestRoot);input_reload_required=($WubiOperation -eq 'install');message='文件与权限校验通过。请注销并重新登录以重新加载输入法；实际候选仍需验收。'}
} catch {
    $failure=$_.Exception.Message; $rollback='未修改目标'
    if ($changed.Count -gt 0 -and $null -ne $journal -and $WubiOperation -eq 'install') {
        try {
            foreach ($i in $changed) { if ((Hash-File $plan.targets[$i].source) -notin @($plan.targets[$i].sha256,$expectedHashes[$i])) {throw '恢复遇到外部变化或部分写入，保留现场'} }
            foreach ($i in $changed) { Put-Target $plan.targets[$i].source $originals[$i] @($plan.targets[$i].sha256,$expectedHashes[$i]) $journal.acl[$i] }
            $journal.phase='rolled_back'; Save-Json $journalPath $journal; $rollback='原件与权限已恢复'
        } catch { $rollback='恢复未完成：'+$_.Exception.Message }
    } elseif ($changed.Count -gt 0) { $rollback='恢复未完成；可重新执行还原，备份与日志保留' }
    Save-Json $WubiReportPath @{success=$false;operation=$WubiOperation;real_installation=(!$WubiTestRoot);message=($failure+'；'+$rollback)}
    exit 1
} finally {
    if ($locked) {$mutex.ReleaseMutex()}; if ($null -ne $mutex) {$mutex.Dispose()}
}
