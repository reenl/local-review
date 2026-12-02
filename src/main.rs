fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    review::run(&args, &mut review::StdoutWriter, &mut review::StderrWriter)
}
