param(
  [Parameter(Mandatory=$true)][string]$Exe,
  [Parameter(Mandatory=$true)][string]$UrlFile,
  [Parameter(Mandatory=$true)][int]$Concurrency,
  [Parameter(Mandatory=$true)][string]$OutDir,
  [Parameter(Mandatory=$true)][string]$Label,
  [int]$Repeats = 3,
  [int]$SampleMs = 100,
  [switch]$AllowPrivate
)

$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class JobProbe {
    [StructLayout(LayoutKind.Sequential)]
    public struct BASIC_LIMIT {
        public long PerProcessUserTimeLimit;
        public long PerJobUserTimeLimit;
        public uint LimitFlags;
        public UIntPtr MinimumWorkingSetSize;
        public UIntPtr MaximumWorkingSetSize;
        public uint ActiveProcessLimit;
        public UIntPtr Affinity;
        public uint PriorityClass;
        public uint SchedulingClass;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct IO_COUNTERS {
        public ulong ReadOperationCount;
        public ulong WriteOperationCount;
        public ulong OtherOperationCount;
        public ulong ReadTransferCount;
        public ulong WriteTransferCount;
        public ulong OtherTransferCount;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct EXTENDED_LIMIT {
        public BASIC_LIMIT BasicLimitInformation;
        public IO_COUNTERS IoInfo;
        public UIntPtr ProcessMemoryLimit;
        public UIntPtr JobMemoryLimit;
        public UIntPtr PeakProcessMemoryUsed;
        public UIntPtr PeakJobMemoryUsed;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct ACCOUNTING {
        public long TotalUserTime;
        public long TotalKernelTime;
        public long ThisPeriodTotalUserTime;
        public long ThisPeriodTotalKernelTime;
        public uint TotalPageFaultCount;
        public uint TotalProcesses;
        public uint ActiveProcesses;
        public uint TotalTerminatedProcesses;
    }
    [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)]
    static extern IntPtr CreateJobObject(IntPtr a, string name);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool QueryInformationJobObject(IntPtr job, int infoClass, out ACCOUNTING info, int len, IntPtr ret);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool QueryInformationJobObject(IntPtr job, int infoClass, out EXTENDED_LIMIT info, int len, IntPtr ret);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool CloseHandle(IntPtr h);

    public static IntPtr Create() { return CreateJobObject(IntPtr.Zero, null); }
    public static bool Assign(IntPtr job, IntPtr process) { return AssignProcessToJobObject(job, process); }
    public static double[] Query(IntPtr job) {
        ACCOUNTING acct;
        EXTENDED_LIMIT ext;
        bool okA = QueryInformationJobObject(job, 1, out acct, Marshal.SizeOf(typeof(ACCOUNTING)), IntPtr.Zero);
        bool okE = QueryInformationJobObject(job, 9, out ext, Marshal.SizeOf(typeof(EXTENDED_LIMIT)), IntPtr.Zero);
        if (!okA || !okE) return null;
        return new double[] {
            acct.TotalUserTime / 10000000.0,
            acct.TotalKernelTime / 10000000.0,
            acct.TotalProcesses,
            acct.ActiveProcesses,
            (double)ext.PeakJobMemoryUsed.ToUInt64(),
            (double)ext.PeakProcessMemoryUsed.ToUInt64()
        };
    }
    public static void Close(IntPtr job) { CloseHandle(job); }
}
"@

$exeFull = (Resolve-Path $Exe).Path
$urls = @(Get-Content $UrlFile | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne '' -and -not $_.StartsWith('#') })
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$cores = [Environment]::ProcessorCount
$results = @()

for ($r = 1; $r -le $Repeats; $r++) {
  $stem = "$Label-c$Concurrency-r$r"
  $outPath = Join-Path $OutDir "$stem.out.txt"
  $errPath = Join-Path $OutDir "$stem.err.txt"

  $psi = New-Object System.Diagnostics.ProcessStartInfo
  $psi.FileName = $exeFull
  $psi.UseShellExecute = $false
  $psi.RedirectStandardOutput = $true
  $psi.RedirectStandardError = $true
  $psi.WorkingDirectory = Split-Path $exeFull
  $psi.Arguments = (@('scrape', '--concurrency', "$Concurrency", '--format', 'json', '--timeout', '45') + $urls) -join ' '

  # Keep the environment identical between the two builds and free of the
  # user's ambient proxy/stealth settings.
  $psi.EnvironmentVariables['OBSCURA_PROXY'] = ''
  $psi.EnvironmentVariables.Remove('OBSCURA_STEALTH')
  $psi.EnvironmentVariables.Remove('OBSCURA_OBEY_ROBOTS')
  $psi.EnvironmentVariables.Remove('OBSCURA_USER_AGENT')
  if ($AllowPrivate) {
    $psi.EnvironmentVariables['OBSCURA_ALLOW_PRIVATE_NETWORK'] = '1'
  } else {
    $psi.EnvironmentVariables.Remove('OBSCURA_ALLOW_PRIVATE_NETWORK')
  }

  $job = [JobProbe]::Create()
  $p = New-Object System.Diagnostics.Process
  $p.StartInfo = $psi
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  [void]$p.Start()
  $assigned = $false
  if ($job -ne [IntPtr]::Zero) {
    $assigned = [JobProbe]::Assign($job, $p.Handle)
  }

  $outTask = $p.StandardOutput.ReadToEndAsync()
  $errTask = $p.StandardError.ReadToEndAsync()
  $peakRootWs = 0
  while (-not $p.HasExited) {
    try {
      $ws = $p.WorkingSet64
      if ($ws -gt $peakRootWs) { $peakRootWs = $ws }
    } catch { }
    Start-Sleep -Milliseconds $SampleMs
  }
  $p.WaitForExit()
  $sw.Stop()

  $stdout = $outTask.Result
  $stderr = $errTask.Result
  Set-Content -Path $outPath -Value $stdout -NoNewline
  Set-Content -Path $errPath -Value $stderr -NoNewline

  $metrics = $null
  if ($assigned) { $metrics = [JobProbe]::Query($job) }
  if ($job -ne [IntPtr]::Zero) { [JobProbe]::Close($job) }

  if ($metrics -ne $null) {
    $user = [double]$metrics[0]
    $kernel = [double]$metrics[1]
    $totalProcs = [int]$metrics[2]
    $activeProcs = [int]$metrics[3]
    $peakCommit = [double]$metrics[4]
    $peakProcCommit = [double]$metrics[5]
  } else {
    $user = $p.UserProcessorTime.TotalSeconds
    $kernel = $p.PrivilegedProcessorTime.TotalSeconds
    $totalProcs = 1
    $activeProcs = 0
    $peakCommit = [double]$p.PeakWorkingSet64
    $peakProcCommit = [double]$p.PeakWorkingSet64
  }

  $wall = $sw.Elapsed.TotalSeconds
  $cpuTotal = $user + $kernel
  $lines = @($stdout -split "`r?`n" | Where-Object { $_.Trim() -ne '' })
  $errorLines = @($lines | Where-Object { $_ -match '"error"\s*:' })

  $results += [pscustomobject]@{
    label              = $Label
    concurrency        = $Concurrency
    repeat             = $r
    wall_s             = [math]::Round($wall, 3)
    user_cpu_s         = [math]::Round($user, 3)
    kernel_cpu_s       = [math]::Round($kernel, 3)
    cpu_total_s        = [math]::Round($cpuTotal, 3)
    avg_cpu_pct        = [math]::Round(($cpuTotal / [math]::Max($wall, 0.001) / $cores) * 100, 1)
    peak_job_commit_mb = [math]::Round($peakCommit / 1MB, 1)
    peak_root_ws_mb    = [math]::Round([math]::Max($peakRootWs, $p.PeakWorkingSet64) / 1MB, 1)
    total_processes    = $totalProcs
    active_processes   = $activeProcs
    exit_code          = $p.ExitCode
    stdout_lines       = $lines.Count
    error_lines        = $errorLines.Count
    job_assigned       = $assigned
    cores              = $cores
    out_file           = $outPath
    err_file           = $errPath
  }
}

$results | ConvertTo-Json -Depth 5
