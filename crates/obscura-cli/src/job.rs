//! Process containment for CLI workers.
//!
//! Windows workers are assigned to a job object with
//! `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`. `ContainedChild` owns the guard for
//! both scrape and serve workers, so dropping the wrapper (including on pool
//! shutdown or panic) closes the job and terminates the worker plus any
//! descendants it created. Other platforms keep their existing `kill_on_drop`
//! behavior.

use std::process::ExitStatus;

use tokio::process::Child;

#[cfg(windows)]
pub struct ProcessJob(isize);

#[cfg(windows)]
impl ProcessJob {
    fn new() -> std::io::Result<Self> {
        use windows_sys::Win32::System::JobObjects::{
            CreateJobObjectW, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JobObjectExtendedLimitInformation,
        };

        // SAFETY: both pointers are null, which asks for an unnamed job with
        // default security attributes.
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let job = Self(handle as isize);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: the structure is initialized and its size is passed exactly.
        let ok = unsafe {
            SetInformationJobObject(
                job.0 as _,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as *const _,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(job)
    }

    fn assign_pid(&self, pid: u32) -> std::io::Result<()> {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
        use windows_sys::Win32::System::Threading::OpenProcess;

        // PROCESS_SET_QUOTA | PROCESS_TERMINATE. The handle is only needed for
        // the assignment; the job keeps the containment after it is closed.
        const ACCESS: u32 = 0x0100 | 0x0001;
        // SAFETY: the PID is live and the access mask is the documented pair
        // required by AssignProcessToJobObject.
        let process = unsafe { OpenProcess(ACCESS, 0, pid) };
        if process.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: both handles are valid for the duration of the call.
        let ok = unsafe { AssignProcessToJobObject(self.0 as _, process) };
        let error = if ok == 0 {
            Some(std::io::Error::last_os_error())
        } else {
            None
        };
        // SAFETY: the process handle is owned by this function.
        unsafe { CloseHandle(process) };
        match error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Attach `child` to a new kill-on-close job. If the platform refuses the
    /// assignment, the worker still runs with the existing `kill_on_drop`
    /// behavior; the warning is the only signal that containment is reduced.
    pub fn for_child(child: &Child) -> Option<Self> {
        let job = match Self::new() {
            Ok(job) => job,
            Err(error) => {
                tracing::warn!("could not create worker job object: {}", error);
                return None;
            }
        };
        let Some(pid) = child.id() else {
            tracing::warn!("could not assign an exited worker to a job object");
            return None;
        };
        if let Err(error) = job.assign_pid(pid) {
            tracing::warn!("could not assign worker {} to a job object: {}", pid, error);
            return None;
        }
        Some(job)
    }
}

#[cfg(windows)]
impl Drop for ProcessJob {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;

        // SAFETY: the handle was created by CreateJobObjectW and is closed once.
        unsafe { CloseHandle(self.0 as _) };
    }
}

#[cfg(not(windows))]
pub struct ProcessJob;

#[cfg(not(windows))]
impl ProcessJob {
    pub fn for_child(_child: &Child) -> Option<Self> {
        Some(Self)
    }
}

/// A spawned CLI worker that keeps its process-tree containment alive.
///
/// `kill_on_drop` on the direct child is not enough for a worker process: it
/// can create its own children (render helpers, subprocess transports), and
/// those outlive the direct child kill. This wrapper owns the job handle next
/// to the child so dropping it closes both together.
pub struct ContainedChild {
    child: Child,
    _job: Option<ProcessJob>,
}

impl ContainedChild {
    /// The child can execute briefly between `spawn` and job assignment. Do not
    /// hand it work that creates descendants until this returns. Serve workers
    /// only bind a port here and scrape workers wait for stdin, so neither
    /// processes client work before the job owns it.
    pub fn spawn(command: &mut tokio::process::Command) -> std::io::Result<Self> {
        let child = command.kill_on_drop(true).spawn()?;
        let job = ProcessJob::for_child(&child);
        Ok(Self { child, _job: job })
    }

    pub fn id(&self) -> Option<u32> {
        self.child.id()
    }

    pub fn take_stdin(&mut self) -> Option<tokio::process::ChildStdin> {
        self.child.stdin.take()
    }

    pub fn take_stdout(&mut self) -> Option<tokio::process::ChildStdout> {
        self.child.stdout.take()
    }

    pub fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }

    pub async fn wait(&mut self) -> std::io::Result<ExitStatus> {
        self.child.wait().await
    }

    pub async fn kill(&mut self) -> std::io::Result<()> {
        self.child.kill().await
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use tokio::process::Command;

    #[test]
    fn creates_a_kill_on_close_job() {
        assert!(ProcessJob::new().is_ok());
    }

    #[test]
    fn contained_child_spawns_with_a_job_and_reaps_after_kill() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let mut command = Command::new("cmd");
            command.args(["/C", "ping -n 30 127.0.0.1 > nul"]);
            let mut child = ContainedChild::spawn(&mut command).expect("contained spawn");
            assert!(child._job.is_some(), "contained child must own a job");
            assert!(child.id().is_some());
            assert!(child.try_wait().unwrap().is_none());
            child.kill().await.expect("kill contained child");
            let _ = tokio::time::timeout(std::time::Duration::from_secs(5), child.wait())
                .await
                .expect("contained child should be reaped")
                .expect("contained child wait");
        });
    }

    #[test]
    fn closing_the_job_kills_an_assigned_child() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        runtime.block_on(async {
            let mut child = Command::new("cmd")
                .args(["/C", "ping -n 30 127.0.0.1 > nul"])
                .spawn()
                .unwrap();
            let job = ProcessJob::for_child(&child).expect("job assignment");
            assert!(child.try_wait().unwrap().is_none());
            drop(job);
            // The job is allowed to choose the exit code. The timeout is the
            // assertion: the child was still running before drop, and must be
            // reaped promptly after the job handle closes.
            let _status = tokio::time::timeout(std::time::Duration::from_secs(5), child.wait())
                .await
                .expect("job close should terminate the child")
                .unwrap();
        });
    }
}
