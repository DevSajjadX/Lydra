//! Starts a job on Windows, in a Job Object of its own. The object holds the program and everything the program starts,
//! and it ends with lydrad: Windows closes its last handle then, even after a crash.
use crate::jobs::Job;
use crate::runner::Exit;
use process_wrap::tokio::{CommandWrap, CreationFlags, JobObject, JobObjectChild, JobObjectHandle, KillOnDrop};
use std::any::Any;
use std::io;
use std::os::windows::io::{AsHandle, AsRawHandle};
use std::path::Path;
use std::process::Stdio;
use tokio::process::{ChildStderr, ChildStdout};
use windows_sys::Win32::System::JobObjects::{
    JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

pub struct Group(JobObjectHandle);

impl Group {
    /// shortcut: ends the job at once, as `kill` does. A program without a console gets no polite stop signal on Windows.
    pub fn stop(&self) {
        self.kill();
    }
    pub fn kill(&self) {
        let _ = self.0.terminate(1);
    }
    /// The program ended by itself: what it left running goes on, as on macOS and Linux.
    pub fn release(&self) {
        let none = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        // SAFETY: the handle is open while `self` lives, and the size is the one of the struct passed.
        unsafe {
            SetInformationJobObject(
                self.0.as_handle().as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const none).cast(),
                size_of_val(&none) as u32,
            )
        };
    }
}

pub struct Spawned {
    pub group: Group,
    pub out: ChildStdout,
    pub err: ChildStderr,
    /// The program's own exit code, without a wait for its helpers.
    pub wait: tokio::task::JoinHandle<Exit>,
}

pub fn spawn(job: &Job, cwd: &Path, token: Option<&str>) -> io::Result<Spawned> {
    let mut cmd = CommandWrap::with_new(&job.cmd[0], |c| {
        c.args(&job.cmd[1..])
            .current_dir(cwd)
            .env_remove("LYDRA_JOB_TOKEN")
            .env_remove("LYDRA_JOB")
            .envs(&job.env)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(t) = token {
            c.env("LYDRA_JOB_TOKEN", t).env("LYDRA_JOB", &job.name);
        }
    });
    let mut child = cmd.wrap(CreationFlags(CREATE_NO_WINDOW)).wrap(KillOnDrop).wrap(JobObject).spawn()?;
    let missing = || io::Error::other("job object");
    let group = Group((&*child as &dyn Any).downcast_ref::<JobObjectChild>().ok_or_else(missing)?.job_handle().clone());
    let (out, err) = (child.stdout().take().ok_or_else(missing)?, child.stderr().take().ok_or_else(missing)?);
    let wait = tokio::spawn(async move { child.inner_mut().wait().await.ok().and_then(|s| s.code()).map_or(Exit::Code(-1), Exit::Code) });
    Ok(Spawned { group, out, err, wait })
}
