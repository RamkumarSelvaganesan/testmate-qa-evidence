//! `testmate-nm-host`: the native-messaging host as its own binary (used
//! by tests and for manual checks). The installed app registers its own
//! executable instead, which runs the same code when a browser starts it.

fn main() {
    std::process::exit(testmate_nm_host::run_host());
}
