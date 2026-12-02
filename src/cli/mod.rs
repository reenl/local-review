use crate::output::OutputWriter;

pub fn run(args: &[String], output: &mut dyn OutputWriter) {
    let _ = args;
    output.write_line("hello world");
}
