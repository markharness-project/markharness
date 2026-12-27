//! 偽の `markharness-gui`。受け取ったものを出力し、指定された終了コードで終わる。

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

fn main() {
    // どの markharness-gui が起動したかを、テストが見分けるために出す。
    if std::env::var_os("FAKE_GUI_PRINT_EXE").is_some() {
        let exe = std::env::current_exe().expect("current_exe");
        println!("exe={}", exe.to_string_lossy());
    }
    for arg in std::env::args_os().skip(1) {
        println!("arg={}", arg.to_string_lossy());
    }
    let bin = std::env::var_os("MARKHARNESS_BIN").unwrap_or_default();
    println!("MARKHARNESS_BIN={}", bin.to_string_lossy());
    if std::env::var_os("FAKE_GUI_CTRL_C").is_some() {
        wait_for_ctrl_c();
    }
    let code = std::env::var("FAKE_GUI_EXIT_CODE").map_or(0, |v| v.parse().expect("exit code"));
    std::process::exit(code);
}

static CTRL_C: AtomicBool = AtomicBool::new(false);

/// 自分のコンソール(Unix ではプロセスグループ)に Ctrl+C を送る。受け取れば、後片付けをして
/// 130 で終わる。届かなければ、テストが止まらないように 3 で終わる。
fn wait_for_ctrl_c() -> ! {
    send_ctrl_c();
    for _ in 0..500 {
        if CTRL_C.load(Ordering::SeqCst) {
            // 起動元が待たずに終わるなら、この間に終わる。
            std::thread::sleep(Duration::from_millis(500));
            println!("cleanup done");
            std::process::exit(130);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    std::process::exit(3);
}

#[cfg(windows)]
fn send_ctrl_c() {
    type Handler = unsafe extern "system" fn(u32) -> i32;
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<Handler>, add: i32) -> i32;
        fn GenerateConsoleCtrlEvent(event: u32, process_group: u32) -> i32;
    }
    unsafe extern "system" fn on_ctrl_c(_: u32) -> i32 {
        CTRL_C.store(true, Ordering::SeqCst);
        1
    }
    // SAFETY: 宣言は Win32 API に合わせている。ハンドラーは、アトミックに書くだけである。
    unsafe {
        assert_ne!(SetConsoleCtrlHandler(Some(on_ctrl_c), 1), 0);
        assert_ne!(GenerateConsoleCtrlEvent(0, 0), 0);
    }
}

#[cfg(unix)]
fn send_ctrl_c() {
    const SIGINT: i32 = 2;
    unsafe extern "C" {
        fn signal(signum: i32, handler: extern "C" fn(i32)) -> usize;
        fn kill(pid: i32, signum: i32) -> i32;
    }
    extern "C" fn on_ctrl_c(_: i32) {
        CTRL_C.store(true, Ordering::SeqCst);
    }
    // SAFETY: 宣言は libc に合わせている。ハンドラーは、アトミックに書くだけである。
    unsafe {
        assert_ne!(signal(SIGINT, on_ctrl_c), usize::MAX);
        assert_eq!(kill(0, SIGINT), 0);
    }
}
