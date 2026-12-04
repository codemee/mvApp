[English](DEVELOPMENT.en.md) | **繁體中文**

# mvApp 開發與技術說明

一般使用說明請見 [README](../README.md)。本文件給想建置、修改或了解內部運作的開發者。

## 環境與建置

- 平台：Windows（目標 `x86_64-pc-windows-msvc`）與 macOS 11 以上（Apple Silicon 或 Intel，以本機架構建置）。
- 工具：Rust stable（edition 2024）。Windows 另需 Visual Studio Build Tools（含 Windows SDK，建置時需要資源編譯器 `rc.exe`）；macOS 打包需要 [uv](https://docs.astral.sh/uv/)（腳本用 Pillow 產生 `.icns`）與 Xcode Command Line Tools（`codesign`、`hdiutil`）。
- 主要相依套件：`eframe`／`egui` 0.37（介面）、`windows` 0.62（Win32 API）、`tray-icon` 0.26（系統匣）、`raw-window-handle` 0.6、`embed-resource`（建置時嵌入資源）。

| 指令 | 用途 |
|---|---|
| `cargo run` | 以 debug 模式執行（會附帶主控台，方便看輸出） |
| `cargo run --release` | 以 release 模式執行（Windows 子系統，沒有主控台） |
| `cargo build --release` | 建置發布版，輸出 `target\release\mvapp.exe`（約 10 MB） |
| `cargo test` | 執行測試（見〈測試〉） |

### 發布版的建置設定

- `.cargo/config.toml` 設定 `-C target-feature=+crt-static`，**靜態連結 VC++ 執行階段**，所以 exe 在沒有安裝 VC++ Redistributable 的電腦上也能直接執行。
- `Cargo.toml` 的 `[profile.release]` 使用 `lto = true`、`codegen-units = 1`、`strip = true`、`panic = "abort"`，縮小檔案大小。
- `build.rs` 在建置時於 `OUT_DIR` 產生資源檔，再透過 `embed-resource` 編譯並嵌入 exe，內容有三項：
  - 資源 1：`app.manifest`，宣告 PerMonitorV2 的 DPI 感知。
  - 資源 2：`assets/icon.ico`（16～256 多尺寸，每個尺寸原生繪製）。系統匣圖示會以序號 2 直接載入，才能取得正確的小尺寸圖像。
  - 版本資訊（`VERSIONINFO`）：顯示名稱與版本號，見下方〈顯示名稱與版本號〉。
  - 資源編譯失敗會讓建置失敗，避免悄悄少了圖示或版本資訊。

### 顯示名稱與版本號

- 顯示名稱是「mvApp-應用程式歸位器」，後面接版本號（例如 `v0.1.2`）。版本號取自 `Cargo.toml` 的 `version`，**升版時只需改那一處**。
- 顯示名稱用在兩類地方：
  - 視窗標題與系統匣提示：`src/i18n.rs` 的 `Tr::app_title()`。中文介面顯示「mvApp-應用程式歸位器 v版本號」，英文介面顯示「mvApp - Move windows between monitors v版本號」。
  - exe 的版本資訊（`FileDescription`、`ProductName`、`FileVersion`、`ProductVersion`）：由 `build.rs` 寫入。**工作列滑過按鈕的提示、工作管理員與檔案內容的「詳細資料」顯示的就是這裡**；沒有版本資訊時，Windows 會退回顯示檔名 `mvapp`。
- 名稱字串在 `src/i18n.rs`（`APP_NAME`）與 `build.rs`（`APP_NAME`）各有一份，改名時兩邊要一起改。
- 下列是內部識別碼，不是顯示名稱，改名時**不要動**，否則會讓既有的設定與單一執行個體機制失效：開機自動執行的登錄值名稱 `mvApp`、Mutex／Event 名稱、設定資料夾 `%APPDATA%\mvapp`、exe 檔名 `mvapp.exe`。

### macOS 版

- Windows 專屬的程式用 `#[cfg(windows)]` 隔開，macOS 的對應實作放在 `src/mac/`，**模組名稱與介面和 Windows 版相同**（`monitors`、`windows_list`、`icons`、`autostart`、`single_instance`，以及 `hotkey`、`mover`、`tray` 內的平台函式），`main.rs` 依平台選用，`app.rs` 幾乎不需要分平台。
- 視窗列舉與搬移用輔助使用（Accessibility）API（`src/mac/ax.rs`）：視窗代號是 `(pid << 32) | CGWindowID`，CGWindowID 由私有函式 `_AXUIElementGetWindow` 取得（yabai、Rectangle 等也用它）。沒有授權時 `list()` 回傳空清單，狀態列提示使用者授權。
- 座標使用 CoreGraphics 的全域座標（左上為原點、point），與 AX 回報的視窗位置同一套；可用範圍與名稱、縮放取自 `NSScreen`（只能在主執行緒呼叫）。
- 使用系統原生標題列，所以沒有 `window_chrome`／`win_frame`。主視窗的顯示／隱藏／喚到前景（`src/mac/window.rs`）一律丟回主佇列（`dispatch2`）；視窗內容 view 的指標由 `raw-window-handle` 取得。
- 全域快捷鍵用 `global-hotkey` crate（Carbon `RegisterEventHotKey`，依實體按鍵位置）；錄製快捷鍵時以 `CGEventSourceKeyState` 查詢實際按鍵（`Cmd+C` 等不會產生 egui 按鍵事件）。
- 開機自動執行寫入 `~/Library/LaunchAgents/io.github.codemee.mvapp.plist`；單一執行個體用 `~/Library/Application Support/mvapp/instance.sock`（Unix domain socket）。
- 選單列圖示是單色 template 圖示（`assets/tray-macos.png`），系統依淺色／深色選單列自動著色。
- **應用程式圖示**：Dock 與 Finder 的圖示完全由 app bundle 內的 `mvapp.icns` 決定，程式執行時**不呼叫** `with_icon`／`setApplicationIconImage`，所以不會因為有沒有在執行而改變。`assets/icon-macos.png` 是把圖案放在 Apple 範本圓角方塊（1024 畫布中佔 824px）上的版本，風格與 App Store、地圖、Finder 一致（macOS 會替沒有自己方塊的透明圖示加灰色底板，滿版圖示又會顯得過大）。圖案改了之後用 `uv run scripts/export_macos_icon.py` 重新產生（同時產生 `tray-macos.png`）。
- 啟動時隱藏主視窗，`Info.plist` 設 `LSUIElement`（沒有 Dock 圖示）；`src/mac/window.rs` 在顯示視窗時切成 `Regular`（Dock 出現）、隱藏時切回 `Accessory`。
- 雲端打包：`.github/workflows/release.yml` 在發布 GitHub Release 時，於 `macos-15` 跑測試、`scripts/build_macos.py`、啟動檢查，並把 DMG 與 `.sha256` 附加到該 release（tag 必須等於 `v` ＋ `Cargo.toml` 版本）；同一個 workflow 也在 `windows-latest` 建置 `mvapp.exe`。
- 建置與打包：`uv run scripts/build_macos.py`，產生 `dist/macos/mvApp.app` 與 `mvApp-版本-macos-架構.dmg`（ad-hoc 簽章，沒有公證）。

## 專案結構

| 檔案 | 職責 |
|---|---|
| `src/main.rs` | 進入點：單一執行個體檢查、圖形後端設定、載入中文字型、建立視窗、記下主視窗 HWND |
| `src/app.rs` | 介面：工具列、螢幕窗格、拖放、狀態列、配色與樣式、啟動與關閉的視窗行為 |
| `src/monitors.rs` | 螢幕列舉（位置、工作區、DPI）；macOS 見 `src/mac/` |
| `src/windows_list.rs` | 視窗列舉與過濾 |
| `src/icons.rs` | 取得視窗圖示並轉成 egui texture（含快取） |
| `src/mover.rs` | 搬移視窗的座標換算與 Win32 呼叫 |
| `src/toolbar.rs` | 工具列圖示按鈕與以 painter 繪製的圖示 |
| `src/window_chrome.rs` | 自繪標題列：應用程式圖示、拖曳區、最小化／最大化／關閉三顆鈕 |
| `src/win_frame.rs` | 自繪標題列需要的原生視窗程序：保留邊框、縮放區、最大化鈕的貼齊版面 |
| `src/tray.rs` | 系統匣圖示、右鍵選單、顯示／隱藏主視窗 |
| `src/hotkey.rs` | 全域快捷鍵：組合鍵的解析與格式、專用執行緒註冊與接收 `WM_HOTKEY` |
| `src/single_instance.rs` | 單一執行個體（具名 Mutex／Event） |
| `src/autostart.rs` | 開機自動執行（寫入登錄檔） |
| `src/settings.rs` | 設定檔的讀寫 |
| `src/i18n.rs` | 介面文字翻譯與系統語言偵測 |
| `src/rect.rs`、`src/platform_dirs.rs` | 與平台無關的矩形、設定資料夾位置 |
| `src/mac/` | macOS 實作（見上方〈macOS 版〉） |
| `scripts/` | macOS 圖示產生與 .app／.dmg 打包 |
| `assets/` | 程式圖示（`icon.png`、`icon.ico`；macOS 為 `icon-macos.png`、`tray-macos.png`） |

## 運作原理

### 螢幕與視窗列舉

- 螢幕：`EnumDisplayMonitors` + `GetMonitorInfoW`，取得完整範圍、工作區、是否為主要螢幕，並用 `GetDpiForMonitor` 取得 DPI；依左邊界、上邊界排序，讓窗格的順序和實體排列一致。
- 視窗：`EnumWindows` 之後，下列視窗會被排除：
  - 不可見的視窗、有擁有者（owner）的視窗。
  - 具有 `WS_EX_TOOLWINDOW` 或 `WS_EX_NOACTIVATE` 且沒有 `WS_EX_APPWINDOW` 的視窗。
  - 被 DWM「cloak」的視窗（例如其他虛擬桌面上的 UWP 視窗）。
  - 沒有標題的視窗、桌面外殼視窗（`Progman`、`WorkerW`）、以及 mvApp 自己的視窗。
- 每個視窗所在的螢幕由 `effective_rect` 取得的矩形決定（`MonitorFromRect`）：一般視窗用 `GetWindowRect`，最小化的視窗改用 `GetWindowPlacement` 的 `rcNormalPosition`。最小化時 `GetWindowRect` 會回傳 (-25600, …) 之類的假座標，不能用來判斷螢幕。
- 介面每 600 ms 重新列舉一次；拖曳進行中暫停，避免清單抖動。

### 圖示取得（`icons.rs`）

依序嘗試：

1. **UWP／封裝應用程式**（只對由 `ApplicationFrameHost.exe` 代管的視窗）：用 `SHGetPropertyStoreForWindow` 讀出視窗的 AppUserModelID，再向 shell 要 `shell:AppsFolder\<AUMID>` 的圖像（`IShellItemImageFactory`）。否則會取到代管程式本身的通用圖示。
2. 視窗圖示：`WM_GETICON`（大、小圖示），再退到類別圖示 `GCLP_HICON`。
3. 執行檔圖示：`SHGetFileInfoW`。

`HICON` 轉成 RGBA 時，沒有 alpha 通道的舊式圖示會改用遮罩補上；shell 回傳的預乘 alpha 位元圖會還原成非預乘。結果以 HWND 為 key 快取成 texture，視窗消失時才移除。

### 搬移視窗（`mover.rs`）

- 座標換算 `map_rect`：把視窗的位置與大小，依「來源螢幕工作區 → 目標螢幕工作區」的比例換算，再夾限在目標工作區內。這個函式是純函式，有單元測試。
- 流程：
  - 一般視窗：`GetWindowRect` → 換算 → `SetWindowPos`。
  - 最大化／最小化的視窗：`GetWindowPlacement` 取得 `rcNormalPosition` → 換算 → `SetWindowPlacement`，只改「還原後的位置」並維持原本的顯示狀態，不會先還原再重新最小化而閃動。
  - 最小化視窗的隱藏主視窗：Delphi 等程式的工作列按鈕是一個隱形的代理視窗（例如 PortableApps 的 `TApplication`），真正的主視窗（`TfrmMenu`）是同行程中隱藏的另一個視窗。搬移最小化的視窗時，會用 `hidden_siblings` 找出同行程、隱藏、有標題、非工具視窗，且原本與它在同一個螢幕的視窗，一併換算搬移；否則下次顯示時仍會出現在舊位置（甚至已不存在的螢幕範圍）。
- 跨 DPI 的螢幕之間，系統可能在第一次移動後又調整大小，所以 `SetWindowPos` 會呼叫兩次。
- 失敗（常見原因是目標視窗以系統管理員身分執行，被 UIPI 擋下）會以 `MoveError` 回傳，由介面依語言顯示訊息，不會讓程式當掉。

### 介面與拖放（`app.rs`）

- 使用 egui 的 `dnd_drag_source`／`dnd_drop_zone`，拖放的 payload 是視窗 HWND。放開時若目標螢幕與視窗目前所在螢幕不同，才會呼叫搬移。
- 版面：寬度夠時（每個窗格至少 300 px）窗格左右並排、等寬；否則改為上下排列，整體可捲動。
- 注意：`dnd_drop_zone` 在拖曳期間會改用 `widgets.inactive`／`widgets.active` 的樣式重繪放置區，所以 `apply_styles` 刻意把這兩組樣式設成「靜止時與窗格一致、可放置時帶強調色外框」，拖放回饋才會正確。
- 狀態列的訊息以資料（`Status`）保存，而不是文字，這樣切換語言時能即時重新翻譯。

### 系統匣與視窗生命週期（`tray.rs`、`app.rs`）

- 啟動時只顯示在系統匣。但 eframe 會在第一幀畫完後無條件呼叫 `set_visible(true)`，所以 `with_visible(false)` 擋不住。做法是：
  1. 視窗建立後立即把它設成 `WS_EX_LAYERED` 且 alpha 為 0（全透明）。
  2. 等到第二個影格，用 Win32 `ShowWindow(SW_HIDE)` 隱藏，並還原不透明。
  3. 這樣使用者不會看到視窗閃一下。
- 顯示／隱藏都直接用 Win32 操作主視窗 HWND，而不是 egui 的 `ViewportCommand`，因為系統匣事件可能在 egui 更新迴圈之外發生，隱藏中的視窗也不會被重繪。
- 按下關閉鈕：攔截 `close_requested`，送出 `CancelClose` 並隱藏視窗。
- `Esc`：`App::logic` 在主視窗按下 `Esc` 時送出 `ViewportCommand::Close`，與關閉鈕走同一條流程（有系統匣就縮回系統匣）。錄製快捷鍵（`capturing`）與拖曳視窗圖示（`DragAndDrop::has_any_payload`）時不處理，因為那兩種情況的 `Esc` 是「取消」；啟動的前兩個影格也略過。
- 右鍵選單「結束」：設定旗標、對主視窗送 `WM_CLOSE` 走正常關閉流程；若視窗隱藏時沒有被處理，1.5 秒後強制結束行程。
- 若系統匣圖示建立失敗，程式會直接顯示主視窗，且關閉視窗就是結束程式，避免使用者找不到它。

### 自繪標題列（`window_chrome.rs`、`win_frame.rs`）

主視窗以 `with_decorations(false)` 建立，不用系統標題列，**主工具列兼任標題列**。做法參考 FEditor 的 `docs/windows-titlebar.md`（那裡有完整的問題與除錯記錄）。

| 項目 | 規格 |
|---|---|
| 工具列高度 | 固定 42（`BAR_HEIGHT`）= 34 高的按鈕加上下各 4；24×24 的圖示與其他按鈕都在其中垂直置中 |
| 工具列內距 | 上、下、右為 0（視窗按鈕緊貼上緣與右緣），左為 4 |
| 圖示 | 取自 `icon.ico` 手工調過線條的原生尺寸，存成 `assets/icon-24.png`、`icon-32.png`、`icon-40.png`、`icon-48.png`、`icon-64.png`，依 `24 × pixels_per_point` 挑不小於它的最小一個（100% 用 24、125% 用 32、150% 用 40、200% 用 48），並放在整數像素位置避免插值變糊 |
| 視窗按鈕 | 46×42，緊貼；滑過去底色填滿整格、無圓角。最小化與最大化為淺灰底（`Palette::hover`），關閉為紅底（`#E81123`）白字 |
| 提示文字 | 「最小化」「還原／最大化」「關閉」（英文 Minimize／Restore／Maximize／Close） |

- **拖曳與最大化**：工具列先登記整條的拖曳區（`window_chrome::drag_area`），**要在其他元件之前登記**，按鈕疊在上面，點到按鈕才不會變成拖曳視窗。按下開始拖曳送 `ViewportCommand::StartDrag`，雙按送 `Maximized(!目前狀態)`。
- **關閉鈕**送 `ViewportCommand::Close`，由 `App::logic` 攔下，有系統匣時改為縮回系統匣。
- **視窗程序**（`win_frame::install`，在 `main.rs` 取得 HWND 後呼叫；以 `SetWindowLongPtrW(GWLP_WNDPROC)` 掛上，不用 `SetWindowSubclass`）攔三種訊息：
  - `WM_NCCALCSIZE`：**保留原生的左、右、下邊框**，只把標題列收回客戶區；最大化時上緣再加上 `SM_CYSIZEFRAME + SM_CXPADDEDBORDER`，避免內容被裁切。這是 Windows 11 貼齊版面選單會出現的關鍵，不能把整個非客戶區清空。裝好之後立刻 `SetWindowPos(SWP_FRAMECHANGED …)` 強迫重算。
  - `WM_NCHITTEST`：未最大化時，邊緣 6 點（四角 12 點，依 DPI 放大）回傳 `HTLEFT`、`HTTOP`、`HTTOPLEFT`…；在自繪最大化鈕範圍內回傳 `HTMAXBUTTON`；其餘一律 `HTCLIENT`。`lParam` 座標是有號 16 位元。
  - 最大化鈕上的滑鼠訊息：回傳 `HTMAXBUTTON` 後，這些訊息會變成非客戶區訊息，不會到 egui。所以 `WM_NCMOUSEMOVE` 設懸停旗標（UI 畫灰底，訊息照常交還系統，貼齊版面靠它觸發）、`WM_NCLBUTTONUP` 送 `WM_SYSCOMMAND`（`SC_MAXIMIZE`／`SC_RESTORE`）、`WM_NCLBUTTONDOWN` 回傳 0。旗標亮著時每個畫面用 `GetCursorPos` 重新確認，約每 60 ms 重繪。
- 代價：滑鼠停在最大化鈕上時 egui 看不到游標，所以這顆鈕**沒有 tooltip**（由貼齊版面選單取代）。
- 與系統匣的啟動流程相容：`install` 在 `make_invisible_for_startup` 之前呼叫，視窗仍是先全透明、第二個影格再隱藏。

### 全域快捷鍵（`hotkey.rs`、`app.rs`）

- 預設 `Ctrl+Shift+M`，按下時呼叫 `tray::show_main()` 顯示主視窗並喚到前景。使用 Win32 `RegisterHotKey`（加上 `MOD_NOREPEAT`），不需額外相依套件。
- **專用執行緒**：`RegisterHotKey(NULL, …)` 要求註冊與接收 `WM_HOTKEY` 在同一條執行緒，而 eframe 的事件迴圈不處理執行緒訊息。所以 `hotkey::start` 另開一條執行緒跑 `GetMessageW` 迴圈：
  - 先用 `PeekMessageW` 建立訊息佇列，再把執行緒 ID 回報給呼叫端（避免 `PostThreadMessageW` 太早送出而失敗）。
  - 變更快捷鍵時，`hotkey::set` 把新組合與回覆用的 channel 送進佇列，以 `PostThreadMessageW(WM_APP)` 喚醒該執行緒，由它取消舊註冊、註冊新組合，並同步回傳成功與否（失敗通常是被其他程式佔用）。
- **組合鍵格式**：`Hotkey { ctrl, alt, shift, vk }`。文字格式如 `Ctrl+Shift+M`，同時是設定檔的存放格式（`hotkey=Ctrl+Shift+M`），`parse` 不分大小寫。必須包含 `Ctrl` 或 `Alt`；主鍵限 `A`–`Z`、`0`–`9`、`F1`–`F12`。`Hotkey::is_common` 另外擋掉常用快捷鍵（只限沒有 Shift 的 `Ctrl+A/C/V/X/Z/Y/S/P/F/O/N/W/T/R`、`Ctrl+0`–`9`、`Ctrl+F4`、`Ctrl+F5`、`Alt+F4`），因為全域快捷鍵優先於各程式自己的快捷鍵，會讓這些功能在整個系統失效；`parse` 也會拒絕，所以設定檔裡被手動改成這類組合時會退回預設值。egui 按鍵由 `Key::name()` 轉為虛擬鍵碼。設定檔內容不合法時退回預設值。
- **設定面板**（`app.rs`）：工具列的鍵盤按鈕切換 `hotkey_panel`，面板是浮動的 `egui::Area`（`Order::Foreground`，靠右對齊工具列下緣），疊在內容上方而不是 `Panel`，所以展開時不會壓縮主視窗的版面。寬度上限 360，視窗太窄時隨視窗縮小。
  - 錄製：點按鈕後 `capturing = true`，並**先取消全域註冊**，否則按下舊組合時訊息會被全域快捷鍵攔走，視窗收不到按鍵。下一個 `Event::Key`（按下、非重複）即為新組合；`Esc` 取消。注意 egui-winit 會把 `Ctrl+X/C/V` 轉成 `Event::Cut/Copy/Paste` 且**不會再送 `Event::Key`**；而且剪貼簿沒有可貼上的內容時，連 `Paste` 事件都不會有。所以只靠 egui 事件會漏掉這幾組，`poll_capture` 同時用 `hotkey::poll_pressed`（`GetAsyncKeyState`，與前一次狀態比對出「剛按下」的鍵，並讀取當下的 Ctrl／Alt／Shift）直接查詢實際按鍵。開始錄製時先 `snapshot` 一次，避免把已按著的鍵當成新按下；錄製期間每 30 ms 重繪一次，避免漏掉很短的按鍵。`Esc` 仍走 egui 事件。
  - 錯誤提示（`hotkey_msg`）在開始錄製、取消錄製、收合面板時都會清掉，重新打開面板不會殘留上次的紅字。
  - 套用：`apply_hotkey` 先註冊；成功才寫入設定，失敗則恢復舊的註冊並顯示「已被其他程式使用」。
  - 離開錄製的所有路徑（取消、收合面板、關閉視窗縮回系統匣、視窗失去焦點）都會呼叫 `cancel_capture` 恢復註冊，避免快捷鍵停留在未註冊的狀態。
- 面板內容：第一行說明文字，第二行快捷鍵按鈕與「還原預設」圖示（`toolbar::icon_reset`，逆時針圈圈箭頭），列高固定 34 讓兩者垂直置中。操作方式與組合規則放在快捷鍵按鈕的 hover 提示，面板上只在出錯時才多一行紅字。
- 注意：`ui()` 開頭會複製一份 `new_settings` 給工具列修改配色與語言，最後再與 `self.settings` 比對後寫回。快捷鍵是由面板在同一個影格稍後才更新的，所以寫回前必須先把 `new_settings.hotkey` 設成目前的值，否則舊複本會把剛套用的快捷鍵蓋回去（畫面與設定檔還原成舊值，實際註冊的卻是新值）。
- 啟動時註冊失敗會在狀態列提示（`Status::HotkeyStartupFailed`），不會中斷程式。

### 單一執行個體（`single_instance.rs`）

- 啟動最早期建立具名 Mutex `Local\mvApp.SingleInstance`；若已存在（`ERROR_ALREADY_EXISTS`），代表已有實例。
- 第一個實例同時建立自動重設的具名 Event `Local\mvApp.ShowWindow`，並開一條背景執行緒等待它。第二個實例只要 `SetEvent` 就結束，第一個實例收到後會顯示主視窗。
- 名稱前綴 `Local\` 表示只限目前的登入工作階段，不同使用者各自可以執行一份。

### 開機自動執行（`autostart.rs`）

- 在 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 新增名為 `mvApp` 的值，內容是加上引號的目前執行檔完整路徑。只寫入目前使用者的機碼，不需要系統管理員權限。
- 啟動時若發現已啟用、但路徑和目前執行檔不同（例如檔案被搬動過），會自動更新成目前位置。
- 系統匣選單的勾選狀態以登錄檔實際內容為準。

### 設定與多語系（`settings.rs`、`i18n.rs`）

- 設定檔位於 `%APPDATA%\mvapp\settings.txt`，內容是三行 `key=value`：

  ```
  theme=system|light|dark
  lang=system|zh|en
  hotkey=Ctrl+Shift+M
  ```

  只有使用者切換時才會寫入；寫入失敗時靜默略過（設定不是關鍵功能）。
- 語言偏好為「隨系統」時，以 `GetUserDefaultLocaleName` 判斷：`zh` 開頭視為繁體中文介面，其他一律英文。
- 所有介面文字集中在 `i18n.rs` 的 `Tr`；搬移失敗等訊息以列舉（`MoveError`）傳遞，顯示時才翻譯。
- 中文字型：啟動時依序嘗試載入 `C:\Windows\Fonts` 下的 `msjh.ttc`、`msyh.ttc`、`meiryo.ttc` 作為備援字型，否則視窗標題會顯示成方塊。

### 配色與樣式

- 風格參考 Windows 11 Fluent：中性底色、細框群組（標題嵌在框線上）、內部白色清單區、灰色細線條圖示。
- 配色定義在 `app.rs` 的 `Palette`：淺色取自鋼彈 RX-78-2（藍、紅、黃、灰），深色取自新世紀福音戰士初號機（暗紫、螢光綠、橘）。大面積使用中性色，鮮豔色只用在各螢幕的圖示與拖放高亮。
- 淺色／深色各自設定一次 egui 樣式，切換時由 egui 依主題套用。
- 工具列規格：高度 42、內距上下右 0／左 4（見〈自繪標題列〉）、按鈕 34×34、圖示畫布 20×20 置中、按鈕間距 4；一般按鈕圓角 4、狀態按鈕圓角 8；分隔線寬 1，上下外距 5、左右外距 4。工具列圖示全部以 painter 繪製（`toolbar.rs`），不依賴圖檔。

### 圖形後端

Intel 部分驅動的 Vulkan 元件（`igvk64.dll`）在 wgpu 預設使用 Vulkan 時會讓程式一啟動就崩潰。因此 `main.rs` 預設把 `WGPU_BACKEND` 設為 `dx12`；若使用者自行設定了這個環境變數，則尊重其設定。

## 測試

```powershell
cargo test
```

- `mover`：座標換算的單元測試（同尺寸螢幕、不同尺寸螢幕、夾限）。
- `hotkey`：組合鍵的格式化與解析（含不合法輸入、常用快捷鍵會被拒絕）、egui 按鍵轉虛擬鍵碼。實際的註冊與觸發不在單元測試內，需手動驗證。
- `smoke`：螢幕、視窗、圖示列舉的煙霧測試。這些需要在有桌面的登入工作階段中執行。
- `autostart`：實際寫入再刪除 `HKCU` 的 `Run` 值。若執行時使用者已啟用開機自動執行，測試會略過，避免動到真實設定。

## 發布流程

Windows 與 macOS 的成品都由 `.github/workflows/release.yml` 在雲端打包，發布 release 時自動觸發：

1. 更新 `Cargo.toml` 的版本號（與 `Cargo.lock`），跑 `cargo test`。
2. 提交並推送到 `main`。
3. `gh release create vX.Y.Z --title ... --notes-file ...` 建立 release（tag 必須等於 `v` ＋ `Cargo.toml` 版本）。
4. 到 Actions 確認 `Build release apps` 兩個 job 都成功，release 附件出現 `mvapp.exe`、`mvApp-版本-macos-arm64.dmg` 與各自的 `.sha256`。
5. 若某個 job 失敗，修正後可手動執行該 workflow 並填入 `release_tag`，重新建置那個 tag 並覆蓋附件。

## 程式圖示

`assets/icon.png`、`assets/icon.ico` 是以 PowerShell 與 `System.Drawing` 繪製的：每個尺寸（16、20、24、32、40、48、64、128、256）各自原生繪製，小尺寸的線條較粗，避免縮小後線條斷裂。箭頭放在視窗內容區（標題列以下）的下半部，和標題列保持距離，讓畫面單純。整體垂直位置經過量測微調（外框中心約 49.6%、像素重心約 50.5%，都在畫布中央 ±1% 內），所以在工作列上看起來垂直置中；只看外框置中是不夠的，要連像素重心一起看，視覺上才不會偏高或偏低。產生圖示的腳本沒有納入版本控制。

## 授權

GPL-3.0-or-later，全文見 [LICENSE](../LICENSE)。
