# or3export

把 Lotus Organizer 97 的 `.OR3` 檔案匯出成現代格式，不需要安裝 Organizer。

| 區段 | 輸出 |
| --- | --- |
| 日曆 (Calendar) | `日曆.csv`、`日曆.ics`（可匯入 Google 日曆、Outlook） |
| 行事曆 (Planner) | `行事曆.csv`、`行事曆.ics` |
| 備忘錄 (To Do) | `備忘錄.csv`、`備忘錄.ics`（VTODO） |
| 地址 (Address) | `地址.csv`、`地址.vcf`（vCard 3.0） |
| 記事本 (Notepad) | `記事本.csv`，以及 `記事本/` 資料夾：每頁一個 `.txt`、原始 `.rtf`、內嵌的 Word 文件與圖片 |
| 紀念日 (Anniversary) | `紀念日.csv`、`紀念日.ics`（每年重複） |
| 通話記錄 (Calls) | `通話記錄.csv` |

CSV 預設是 UTF-8（含 BOM，Excel 可直接開），欄位和 Organizer 自己的「匯出」相同。

## 使用

```
or3export 2021.OR3                 # 輸出到 2021_export\
or3export -o D:\備份 2021.OR3      # 指定輸出資料夾
or3export --info 2021.OR3          # 只看有哪些區段、各幾筆
or3export --big5 2021.OR3          # CSV 改用 Big5，和 Organizer 原本的匯出一樣
or3export --from 2021-03 --to 2021-06 2021.OR3   # 只匯出 2021 年 3～6 月的行事曆、計畫表、待辦事項、通話記錄
or3export --organizer --from 2021-03 --to 2021-06 2021.OR3   # 另輸出 dbf\ 資料夾的 dBASE III 檔，給 Organizer 97 匯入後另存新的 .OR3
or3export --raw 2021.OR3           # 另外輸出每個資料表的全部欄位（除錯用）
```

在 Windows 上也可以直接把 `.OR3` 檔拖曳到 `or3export.exe` 上，程式會詢問要匯出的開始與結束日期（直接按 Enter 表示全部）。日期可寫 `2021-03-15`、`2021/3/15`、`20210315`、`2021-03`（整月）或 `2021`（整年）。記事本、通訊錄、紀念日不受日期區段影響，一律全部匯出。

## 編譯

```
cargo build --release
# 在 Linux 上交叉編譯 Windows 版：
rustup target add x86_64-pc-windows-gnu   # 另需 mingw-w64
cargo build --release --target x86_64-pc-windows-gnu
```

## 檔案格式筆記

`.OR3` 沒有公開規格，以下是從實際檔案分析出來的（程式碼在 `src/or3.rs`）：

* 整個檔案以 16 位元字組儲存，每個字組右旋 1 位元；把每個字組左旋 1 位元就得到真正的內容。
* 內容是一堆記錄，每筆開頭是 `flag, 自身位移, 長度, 記錄編號`（各 4 bytes）。
* `flag = 0xFFFFFFFD` 的記錄是欄位定義：所屬資料表、欄位編號、型別、大小、在記錄中的位移和 UTF-16 欄位名稱。
* 資料記錄的 flag 等於區段類型（0x100 日曆、0x200 行事曆、0x300 備忘錄、0x400 地址、0x510 記事本頁、0x600 紀念日、0x700 通話記錄），`+0x18` 是資料表編號。
* 欄位型別：2/5 = 16 位元整數、3 = 32 位元整數、6 = 字串（位移指向 `長度 + UTF-16 文字`）、8 = 日期時間（年 u16、月、日、時、分、秒）、12 = 二進位資料（記事本的 RTF）。
* 太大的記錄（例如內嵌 Word 物件的記事本頁）以 `flag = 0xFFFFFFFC` 另存，沒有資料表編號，程式用欄位數與內容驗證來判斷它屬於哪個資料表。
