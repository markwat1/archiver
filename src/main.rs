use file_archiver::cli::{parse_args, run};
use file_archiver::error::AppError;

fn main() -> Result<(), AppError> {
    // コマンドライン引数を解析
    let args = parse_args();

    // CLIを実行
    match run(args) {
        Ok(_) => Ok(()),
        Err(e) => {
            eprintln!("エラー: {}", e);
            std::process::exit(1);
        }
    }
}
