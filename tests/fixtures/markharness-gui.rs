//! 偽の `markharness-gui`。受け取ったものを出力し、指定された終了コードで終わる。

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
    let code = std::env::var("FAKE_GUI_EXIT_CODE").map_or(0, |v| v.parse().expect("exit code"));
    std::process::exit(code);
}
