use std::{
    io::{BufReader, Write},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

pub fn probe<T: Send + 'static>(
    program: &str,
    args: &[&str],
    request: &[u8],
    read: impl FnOnce(BufReader<std::process::ChildStdout>) -> Result<T, &'static str> + Send + 'static,
) -> Result<T, &'static str> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                "CLI not found on PATH"
            } else {
                "could not start CLI"
            }
        })?;
    let mut input = child.stdin.take().filter(|_| !request.is_empty());
    let output = child.stdout.take().expect("piped stdout");
    let result = if input
        .as_mut()
        .is_none_or(|input| input.write_all(request).is_ok())
    {
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let _ = sender.send(read(BufReader::new(output)));
        });
        receiver
            .recv_timeout(Duration::from_secs(8))
            .unwrap_or(Err("CLI did not respond within 8 seconds"))
    } else {
        Err("could not write to CLI")
    };
    drop(input);
    let _ = child.kill();
    let _ = child.wait();
    result
}
