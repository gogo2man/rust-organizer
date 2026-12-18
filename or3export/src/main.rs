//! or3export: export Lotus Organizer 97 `.OR3` files.

use or3export::export::{self, parse_day};

use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "\
or3export — 把 Lotus Organizer 97 (.OR3) 檔案匯出成 CSV / iCalendar / vCard / 文字檔

用法:
  or3export [選項] <檔案.OR3>

選項:
  -o, --out <資料夾>   輸出資料夾（預設：<檔名>_export，放在 .OR3 旁邊）
      --info           只列出檔案裡的區段與筆數，不輸出檔案
      --big5           CSV 用 Big5 編碼（和 Organizer 原本的匯出一樣）；預設 UTF-8
      --from <日期>    只匯出這天（含）以後的行事曆、計畫表、待辦事項、通話記錄
      --to <日期>      只匯出到這天（含）為止的上述資料
                       日期可寫 2021-03-15、2021/3/15、20210315、2021-03（整月）或 2021（整年）
                       記事本、通訊錄、紀念日不受區段影響，一律全部匯出
      --organizer      另外輸出給 Organizer 97 匯入用的 dBASE 檔（dbf 資料夾，Big5），CSV 也改成 Big5 .TXT
      --raw            另外把每個資料表的所有欄位原樣輸出到 raw/ 資料夾
      --no-pause       結束時不要等待按 Enter
  -h, --help           顯示說明
  -V, --version        顯示版本

也可以直接把 .OR3 檔拖曳到 or3export.exe 上，程式會詢問要匯出的日期區段（直接按 Enter = 全部）。";

struct Args {
    file: PathBuf,
    out: Option<PathBuf>,
    info: bool,
    big5: bool,
    raw: bool,
    txt: bool,
    dbf: bool,
    pause: bool,
    from: Option<u32>,
    to: Option<u32>,
}

fn ask(prompt: &str, end: bool) -> Option<u32> {
    loop {
        print!("{prompt}");
        let _ = std::io::Write::flush(&mut std::io::stdout());
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            return None;
        }
        match parse_day(&line, end) {
            Ok(d) => return Some(d),
            Err(e) => println!("  {e}"),
        }
    }
}

fn show_day(d: u32) -> String {
    format!("{}-{:02}-{:02}", d / 10000, d / 100 % 100, d % 100)
}

fn parse_args() -> Result<Option<Args>, String> {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let mut a = Args { file: PathBuf::new(), out: None, info: false, big5: false, raw: false, txt: false, dbf: false, pause: argv.len() == 1, from: None, to: None };
    let mut file = None;
    let mut it = argv.into_iter();
    while let Some(x) = it.next() {
        match x.to_str() {
            Some("-h") | Some("--help") => {
                println!("{HELP}");
                return Ok(None);
            }
            Some("-V") | Some("--version") => {
                println!("or3export {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            Some("-o") | Some("--out") => a.out = Some(it.next().ok_or("--out 後面要接資料夾")?.into()),
            Some("--info") => a.info = true,
            Some("--big5") => a.big5 = true,
            Some("--raw") => a.raw = true,
            Some("--organizer") => {
                a.big5 = true;
                a.txt = true;
                a.dbf = true;
            }
            Some("--from") => a.from = Some(parse_day(&it.next().ok_or("--from 後面要接日期")?.to_string_lossy(), false)?),
            Some("--to") => a.to = Some(parse_day(&it.next().ok_or("--to 後面要接日期")?.to_string_lossy(), true)?),
            Some("--no-pause") => a.pause = false,
            Some(s) if s.starts_with('-') && s.len() > 1 => return Err(format!("不認得的選項：{s}")),
            _ => {
                if file.is_some() {
                    return Err("只能指定一個 .OR3 檔".into());
                }
                file = Some(PathBuf::from(x));
            }
        }
    }
    a.file = file.ok_or("請指定 .OR3 檔（用 --help 看說明）")?;
    Ok(Some(a))
}

fn run(a: &Args) -> Result<(), String> {
    let raw = std::fs::read(&a.file).map_err(|e| format!("讀不到 {}：{e}", a.file.display()))?;
    let db = or3::or3::Or3::open(&raw)?;
    let entries = db.entries();
    if a.info {
        println!("檔案：{}", a.file.display());
        println!("區段：");
        for s in &db.sections {
            println!("  {:#06x}  {}", s.section_type, s.name);
        }
        let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
        for e in &entries {
            let k = db.kind_of(e).map(|k| k.default_name()).unwrap_or("?");
            *counts.entry(k.to_string()).or_default() += 1;
        }
        println!("記錄：");
        for (k, n) in counts {
            println!("  {k:<12} {n}");
        }
        return Ok(());
    }
    let out = match &a.out {
        Some(o) => o.clone(),
        None => {
            let stem = a.file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "or3".into());
            a.file.parent().unwrap_or(std::path::Path::new(".")).join(format!("{stem}_export"))
        }
    };
    let (mut from, mut to) = (a.from, a.to);
    if a.pause && from.is_none() && to.is_none() {
        println!("要匯出哪一段時間的行事曆／待辦事項？（例如 2021-03-15、2021-03、2021；直接按 Enter = 全部）");
        from = ask("  開始日期：", false);
        to = ask("  結束日期：", true);
    }
    let range = match (from, to) {
        (None, None) => None,
        (f, t) => Some((f.unwrap_or(0), t.unwrap_or(u32::MAX))),
    };
    if let Some((f, t)) = range {
        if f > t {
            return Err("開始日期晚於結束日期".into());
        }
        println!(
            "匯出區段：{} ～ {}",
            if f == 0 { "最早".into() } else { show_day(f) },
            if t == u32::MAX { "最後".into() } else { show_day(t) }
        );
    }
    let opt = export::Options { out: out.clone(), big5: a.big5, raw: a.raw, range, txt: a.txt, dbf: a.dbf };
    let rep = export::export_all(&db, &opt).map_err(|e| format!("寫入 {} 失敗：{e}", out.display()))?;
    for l in &rep.lines {
        println!("  {l}");
    }
    println!("完成：共寫出 {} 個檔案到 {}", rep.files, out.display());
    Ok(())
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(Some(a)) => a,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("錯誤：{e}");
            return ExitCode::from(2);
        }
    };
    let code = match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("錯誤：{e}");
            ExitCode::FAILURE
        }
    };
    if args.pause && cfg!(windows) {
        println!("\n按 Enter 結束…");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days() {
        assert_eq!(parse_day("2021-03-15", false), Ok(20210315));
        assert_eq!(parse_day("2021/3/5", false), Ok(20210305));
        assert_eq!(parse_day("20210315", true), Ok(20210315));
        assert_eq!(parse_day("2021-02", true), Ok(20210228));
        assert_eq!(parse_day("2024-02", true), Ok(20240229));
        assert_eq!(parse_day("2021", false), Ok(20210101));
        assert_eq!(parse_day("2021", true), Ok(20211231));
        assert!(parse_day("2021-13-01", false).is_err());
        assert!(parse_day("abc", false).is_err());
    }
}
