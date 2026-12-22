# rust-organizer

用 Rust 取代 Lotus Organizer 97 的兩個程式：

* **organizer**（`organizer.exe`，「個人管理」）：手帳風格的個人管理軟體（皮革封面、活頁環、左右對頁、彩色索引標籤、翻頁），有日曆（週計畫／月曆／整月行事曆，含農曆、二十四節氣與傳統節日）、待辦事項、通訊錄、記事本、紀念日和全文搜尋，可以直接匯入 `.OR3` 檔。
* **or3export**（`or3export.exe`）：命令列工具，把 `.OR3` 匯出成 CSV / iCalendar / vCard / 文字檔。說明見 `or3export/README.md`。
* **or3**：兩者共用的 `.OR3` 解析程式庫（格式筆記也在 `or3export/README.md`）。

## 個人管理 (organizer.exe)

* 第一次使用：選單「檔案 → 匯入 Lotus Organizer 檔案 (.OR3)…」，或在命令列執行 `organizer.exe --import 2021.OR3`。重複匯入同一個檔案不會產生重複資料。
* 資料存在 `organizer-data.json`（放在 exe 旁邊，可整個資料夾帶著走；如果該資料夾不能寫入，改存到 `%APPDATA%\RustOrganizer`）。每次修改一秒後自動儲存，並保留上一版 `organizer-data.json.bak`。
* 記事本頁面裡內嵌的 Word 文件或圖片會存到 `organizer-attachments\`，在頁面上點附件名稱即可用預設程式開啟。
* **Google 日曆**：選單「檔案 → Google 日曆訂閱…」，貼上 Google 日曆設定裡「整合日曆」的「iCal 格式的私人網址」。訂閱的行程會以該日曆的顏色顯示在手帳上（唯讀），開著程式時每 30 分鐘自動更新，也可按「立即更新」。訂閱視窗裡每個日曆左邊的色塊可以換成自己喜歡的顏色；「⏰」可以替整個日曆設預設提醒；點開個別 Google 行程可以加「★ 重要」或改提醒時間（這些標記只存在本機，日曆更新後仍會保留）。注意：私人網址等於密碼，會以明碼存在 `organizer-data.json`。
* 也可以用「檔案 → 匯入 .ics 檔」一次性匯入 Google 日曆匯出的 .ics（匯入後可編輯，不會同步）。
* 「檔案 → 依日期區段匯出（給 Organizer 97）…」：預設匯出**手帳裡的資料**（日曆、待辦事項依日期區段；通訊錄、記事本、紀念日全部），輸出 CALENDAR.DBF、TODO.DBF、ADDRESS.DBF、NOTEPAD.DBF＋.DBT、ANNIV.DBF（和 Organizer 97 自己的 dBASE 匯出相同格式：欄位名稱是中文、日期是文字、說明放在 .DBT 備忘欄，Big5），可在 Organizer 97 用「匯入」讀進新檔後另存 .OR3。也可以改選「其他 .OR3 檔」：選一個 .OR3 檔和開始／結束日期，把那段時間的資料匯出成 CSV、.ics、.vcf 和文字檔（和 or3export 相同）。勾選「給 Organizer 97 匯入用」會另外在 `dbf\` 資料夾輸出 dBASE III 檔（CALENDAR.DBF、PLANNER.DBF、TODO.DBF、ADDRESS.DBF、NOTEPAD.DBF＋.DBT、ANNIV.DBF、CALLS.DBF，Big5）；要做成只含這段日期的新 .OR3，就在 Organizer 97 開新檔、用「檔案 → 匯入」選 dBASE 格式匯入這些檔案再存檔。日期與時間分成兩個欄位（例如 START_D、START_T），匯入時對應到開始日期、開始時間。
* 「檔案 → 匯出日曆與紀念日 (.ics)」可匯入 Google 日曆、Outlook、手機行事曆。
* 日曆右上角可切換「週」「月」「整月」，「跳到…」（或 Ctrl+G、選單「檢視 → 跳到日期…」）可直接跳到任何一天。
* 「檔案 → 刪除一段時間的行事曆…」：刪除開始日期在指定區段內的行程（Google 訂閱行程除外），刪除前會先把資料另存成 `organizer-data.刪除前-時間.json` 備份。
* 日曆右上角可切換「週」「月」「整月」。整月模式把整個月攤在左右兩頁（日～三在左、四～六和備忘欄在右），備忘欄列出本月的節日、節氣與紀念日。農曆與節氣支援 1901–2100 年。
* **重要事項與提醒**：新增／編輯行程時可勾選「★ 重要事項」（紅色星號標示）並選擇提醒時間（準時、5 分鐘前…1 週前；整天的行程以當天 08:00 為準）。時間到會跳出置頂的提醒視窗，可選「10 分鐘後再提醒」。程式要開著才會提醒（縮到系統匣也可以），關閉期間錯過的提醒會在下次開啟時補跳（最多 12 小時內）。
* **列印**：「檔案 → 列印…」（Ctrl+P）可列印這一週、這個月（含農曆）、一段日期的行程清單、待辦事項、通訊錄或目前的記事本頁；會用瀏覽器開啟並自動出現列印視窗，也可另存 PDF。
* **文字大小與顏色**：「檢視 → 文字大小與顏色…」可以替日曆、待辦事項、通訊錄、記事本、紀念日各自設定內容文字的大小（70%–250%）和顏色。日曆的重要事項仍為紅色，Google 行程用該日曆的顏色。
* **逐筆顏色**：每一筆行程、待辦事項、聯絡人、記事本頁面、紀念日都可以單獨選顏色（編輯畫面的「顏色」列：預設、8 個常用色或任意顏色），會蓋過分頁的文字顏色設定；Google 行程點開後也能設。
* **已完成的待辦事項**：右頁「已完成」每一項都有「刪除」，也可以「刪除全部已完成…」。
* **開機自動執行**：「檔案 → 設定」勾選後，登入 Windows 時會自動啟動並縮到右下角的系統匣（不佔工作列）；安裝程式也有這個選項。按一下系統匣圖示可叫出視窗，按右鍵可選「結束」。平常按「最小化」也會縮到系統匣（可在設定裡改回縮到工作列）。同時只會有一個個人管理在執行、系統匣只有一個圖示；再開一次程式會直接叫出原本的視窗。
* 注意：資料檔是未加密的純文字 JSON。

## 編譯

```
cargo build --release
# 在 Linux 上交叉編譯 Windows 版（需 mingw-w64）：
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

## 安裝程式

`installer/organizer.nsi`（NSIS 3）會產生 `target/RustOrganizer-Setup-<版本>.exe`：

```
cargo build --release --target x86_64-pc-windows-gnu
makensis installer/organizer.nsi
```

安裝到 `%LOCALAPPDATA%\Programs\RustOrganizer`（不需要系統管理員權限），建立開始功能表與桌面捷徑；資料檔 `organizer-data.json` 會放在同一個資料夾。解除安裝只移除程式檔，保留資料。
