# Mugi 从 Ternlet 和 OpenArc 借什么

把本文放在 **Mugi 的 `example` 目录**，与 [ternlet](./ternlet/) 和 [OpenArc](./OpenArc/) 两个克隆目录同级。按函数名定位，行号随提交变化。Ternlet 对照 [ThomasRohde/ternlet](https://github.com/ThomasRohde/ternlet) workspace 1.27.1，OpenArc 对照 [levochkaa/OpenArc](https://github.com/levochkaa/OpenArc) 的 Desktop 源码，GPUI 基线为 `ae352876`。

**先按问题选入口。** 单页菜单、启动和外部拖放看 Ternlet（01–05）。多浮层、垂直树落点、跨空间拖动和 WebView2 异常恢复看 OpenArc（06–09）。

Mugi 已跑通过中文输入、贴靠布局和沉浸式翻译。第一刀建议只换弹窗的覆盖方式。保留现有窗口、扩展配置和 WebView2 控制器，方便确认移动窗口时的卡顿究竟改善了多少。

## 01 让菜单盖住真实网页

| 顺序 | 文件与搜索词 | 读什么 |
| --- | --- | --- |
| 1 | [crates/app/src/webview_element.rs](./ternlet/crates/app/src/webview_element.rs) · `paint` | GPUI 在绘制时拿到网页布局。位置和尺寸分别乘当前窗口的缩放因子、取整，再把物理像素矩形传给宿主。单网页先看 `set_bounds` 分支。 |
| 2 | [crates/app/src/browser/chrome/mod.rs](./ternlet/crates/app/src/browser/chrome/mod.rs) · `chrome_overlay`、`set_chrome_popup(None)` | 同时看显示与撤销。弹窗退出后必须还原网页区域，否则会留下无法点击的空洞。 |
| 3 | [crates/app/src/browser/chrome/address.rs](./ternlet/crates/app/src/browser/chrome/address.rs) · `popup_cutout` | 用铺满弹窗的 canvas 量出最终位置。与网页共用父窗口客户区坐标，圆角半径也要换算。留意末尾的 `inset(px(-1.))`。 |
| 4 | [crates/webview-host/src/lib.rs](./ternlet/crates/webview-host/src/lib.rs) · `set_chrome_popup`、`arrange_planes` | 顺着宿主找到网页所在的裁剪父窗口。弹窗变化只更新裁剪区域，保留网页控制器。 |
| 5 | [crates/webview-host/src/viewport.rs](./ternlet/crates/webview-host/src/viewport.rs) · `Viewport::new`、`arrange` | 创建应用自己持有的子窗口。用 `CombineRgn` 的 `RGN_DIFF` 从网页矩形减去弹窗区域，交给 `SetWindowRgn`。缺口露出下层 GPUI，鼠标也能落到菜单上。 |

**移植时一起带走的细节**

- 保留布局缓存。网页矩形与缺口都没变化时跳过重复设置。移动顶层窗口时，客户区内相对位置通常不变。
- 保留 GDI 资源所有权处理。设置成功后系统接管 region，失败时调用方释放。临时 hole 在合并后单独释放。
- 当前接口是 `Option<Cutout>`，只描述一个缺口。多级菜单同时展开时，逐个减去实际区域。直接取大包围盒会把菜单之间的网页也挖掉。
- **网页外框仍为矩形。** `CreateRoundRectRgn` 画的是缺口。Lino 遇到的网页圆角锯齿和半透明阴影仍需单独验证。先用实色菜单检查边缘。

**验收** 在滚动的网页上打开菜单，拖动窗口并伸缩侧栏。检查菜单内可点、外侧网页可滚、Esc 后原位置可点。跨不同缩放屏幕再做一次，特别看右下角偏移。若仍卡顿，先对照同一帧的网页矩形和缺口坐标。

## 02 从窗口追到网页

| 想做的事 | 源码入口 | Mugi 可以借的部分 |
| --- | --- | --- |
| 启动与窗口恢复 | [crates/app/src/main.rs](./ternlet/crates/app/src/main.rs) · `main` → [crates/app/src/placement.rs](./ternlet/crates/app/src/placement.rs) · `capture`、`restore`、`fit` | 看窗口创建与恢复范围。拔掉副屏再启动，确认普通窗口仍能移回可见区域。跳过 MCP 子进程分支。 |
| 创建浏览器宿主 | [crates/app/src/browser.rs](./ternlet/crates/app/src/browser.rs) · `init_webview_host` → [crates/webview-host/src/lib.rs](./ternlet/crates/webview-host/src/lib.rs) · `WebViewHost::new` | 看 HWND、用户数据目录和事件接收端如何传递。COM 对象留在 UI 线程，GPUI 前台任务接收 `HostEvent`，回到 `handle_host_event` 更新状态。 |
| 焦点与输入法 | [browser.rs](./ternlet/crates/app/src/browser.rs) · `focus_url_bar` → [address.rs](./ternlet/crates/app/src/browser/chrome/address.rs) · `address_key`，对照 [宿主](./ternlet/crates/webview-host/src/lib.rs) · `focus_host_window`、`focus_page` | 追 Ctrl+L、Esc、切标签三条路径。中文候选框打开时按 Enter，确认只上屏一次，避免误导航。 |
| F11 与视频全屏 | [crates/app/src/browser/fullscreen.rs](./ternlet/crates/app/src/browser/fullscreen.rs) · `page_changed`、`leave_fullscreen` | 读文件末尾的嵌套全屏测试。先 F11 再进视频全屏，退出视频后仍保留 F11。 |

## 03 把横排标签换成 Mugi 的垂直树

先看 [crates/app/src/browser.rs](./ternlet/crates/app/src/browser.rs) 的 `open_tab`、`switch_tab`、`dispose_tab`。界面行只保存稳定的标签 ID，操作触发时再查当前标签。这样拖动排序后，菜单仍能关掉点选的那一页。

| 功能 | 相对路径与入口 | 取舍 |
| --- | --- | --- |
| 切换与固定 | [browser.rs](./ternlet/crates/app/src/browser.rs) · `toggle_pin_tab`、`switch_tab` → [宿主](./ternlet/crates/webview-host/src/lib.rs) · `set_active_tab` | 看前后两个标签的布局更新和焦点交接。固定标签继续保有标签身份。 |
| 标签布局 | [crates/app/src/browser/chrome/tabs.rs](./ternlet/crates/app/src/browser/chrome/tabs.rs) · `pin_slot`、`tab_audio_control` | 借固定分组、音频状态与事件处理。横向宽度分配留给上游，Mugi 按行高计算插入点。 |
| 内外拖放 | [drag.rs](./ternlet/crates/app/src/browser/chrome/drag.rs) · `destination`、`permitted_transfer` 和 [ole.rs](./ternlet/crates/app/src/browser/chrome/ole.rs) · `read_offer`、`DragOver`、`Drop` | 分开看应用内排序与 Windows 外部拖入。分别试网页链接拖进收藏树、外部 URL 拖进地址栏。跨窗口拆合另行验证。 |
| 关闭与撤销 | [close.rs](./ternlet/crates/app/src/browser/chrome/close.rs) · `next_close` → [宿主](./ternlet/crates/webview-host/src/lib.rs) · `request_page_close` → [browser.rs](./ternlet/crates/app/src/browser.rs) · `dispose_tab`、`reopen_closed_tab` | 区分请求关闭和释放资源。用有未保存表单的页面测试取消关闭，跳过 Agent 任务确认逻辑。 |
| 重启恢复 | [browser.rs](./ternlet/crates/app/src/browser.rs) · `save_session`、`startup_tabs` 和 [session.rs](./ternlet/crates/app/src/browser/chrome/session.rs) · `SessionWriter` | 看连续切换时如何合并写入、退出前如何完成最后一次保存。恢复时核对固定顺序、当前页和隐私标签排除。 |

**内存问题要单测。** 此版宿主文件里没找到 `TrySuspend`。切走、挂起、销毁分别记录控制器数量与进程占用，别把隐藏页面当成已回收。另一个容易找错的文件是 [browser/lifecycle.rs](./ternlet/crates/app/src/browser/lifecycle.rs)，那里管的是 Agent 会话。

## 04 收藏、地址栏与数据

- **收藏树** 先读 [crates/app/src/favorites.rs](./ternlet/crates/app/src/favorites.rs) 的 `execute`、`matches_folder`、`merge_imported`，再看 [chrome/bar.rs](./ternlet/crates/app/src/browser/chrome/bar.rs) 的 `insertion`、`is_url_bookmarked`。Mugi 只把文件夹和书签放进树里，展开文件夹不创建 WebView，点击书签走 `open_tab`。关闭标签不删除收藏。
- **地址栏补全** 从 [crates/app/src/url_suggest.rs](./ternlet/crates/app/src/url_suggest.rs) 的 `predict` 读到 `frecency` 和 `dedupe_key`。保留路径大小写不同的测试，再接 [browser.rs](./ternlet/crates/app/src/browser.rs) 的 `move_omnibox_selection`、`cancel_omnibox`。输入变化后按 Enter，确认不会提交上一次选中的旧结果。
- **配置隔离** 对照 [crates/app/src/storage.rs](./ternlet/crates/app/src/storage.rs) 的 `profile_dir`、`session_path_for_profile` 与宿主初始化传入的用户数据目录。若沿用 Mugi 的 SQLite + TOML，借用数据分区思路即可。用两个配置打开同一网站，分别核对登录态和历史。
- **扩展** [crates/app/src/extensions.rs](./ternlet/crates/app/src/extensions.rs) 处理 Ternlet 自有包、授权和站点视图。这里不能证明 Chrome 扩展兼容性。保留 Mugi 已验证过的沉浸式翻译加载路径，改完裁剪后复测扩展弹窗与翻译。

## 05 复制 Ternlet 代码前看依赖

[应用清单](./ternlet/crates/app/Cargo.toml) 使用 gpui-kit。若继续用 gpui-component，优先搬数据、事件和 Win32 逻辑，界面组件按 Mugi 现有写法接入。[宿主清单](./ternlet/crates/webview-host/Cargo.toml) 仍引用 `ternlet-help`、`webmcp-bridge-js` 和 `webmcp-protocol`，连标签 ID 和桥接配置也涉及协议类型。只改弹窗时，从 viewport 和坐标换算开始，避免整包引入。

复制或改编上游代码时，保留 LICENSE 中的原版权声明和 MIT 许可全文。本文依据源码静态阅读，验收步骤供 Windows 实机复测。

## 06 OpenArc 怎样让多个浮层同时盖住网页

Ternlet 的 `Option<Cutout>` 足够验证一个菜单。等浮动侧栏、收藏面板和标签切换器可能同时出现，再看 OpenArc。它把问题分成两类，选择依据是浮层是否需要越出主窗口。

| 场景 | 源码入口 | Mugi 可以借的部分 |
| --- | --- | --- |
| 窗口内浮层 | [platform.rs](./OpenArc/Desktop/openarc-shell/src/platform.rs) · `over_pages` → `marker_rounded` → `parts` → `holes` | 让浮层标出实际边界。每块网页分别与浮层求交，减去网页原点后乘 DPI 缩放。左、上向下取整，右、下向上取整。分屏时同一个面板在两块网页上的缺口不同。 |
| 网页外框和缺口 | [windows.rs](./OpenArc/Desktop/openarc-native/src/windows.rs) · `set_page_holes`、`round_corners`、`holder_procedure` | 按宿主 HWND 缓存缺口。先做网页外框，再逐个用 `RGN_DIFF` 扣除缺口。尺寸变化时重算外框并保留现有缺口。关闭最后一个面板时传空列表，恢复外框。 |
| 可越界的右键菜单 | [popup_menu.rs](./OpenArc/Desktop/openarc-shell/src/ui/popup_menu.rs) · `open_panel`、`open_child`、`close_child`、`dismiss_menu` | 主菜单和每级子菜单各有独立窗口。对照父子菜单如何开关，特别检查 Esc 逐层退出、点击外部收起，以及同一次点击会不会把刚关掉的菜单重新打开。 |

**圆角要分两处看。** 第 01 节的 Ternlet 只把弹窗缺口做圆。OpenArc 还处理网页本身的外框。读 `rounded_hole` 和测试 `a_rounded_hole_stays_inside_its_corners`，看圆角如何拆成矩形条。窗口区域只能决定像素保留或裁掉，不能据此认定半透明阴影和圆角抗锯齿已经解决。

**验收** 让一个面板横跨两块网页，旁边再开一个不相连的浮层。中间露出的网页应能选字。依次关闭浮层，确认另一块缺口仍在。把窗口从 100% 缩放拖到 150% 屏幕，检查边缘漏光、错位和点击穿透。没有分屏时先用单页双浮层验证。

## 07 垂直树拖放、空间切换与分屏

这里优先看 OpenArc。第 03 节的 Ternlet 继续负责解释外部链接怎样进入应用，进入侧栏后再按实际行位置判断落点。

| 交互 | 源码入口 | Mugi 怎么接 |
| --- | --- | --- |
| 文件夹内外的插入线 | [sidebar_drop.rs](./OpenArc/Desktop/openarc-shell/src/ui/window/sidebar_drop.rs) · `slots`、`proposal`、`empty_today_drop` | 用布局测到的行边界。普通行上半插前、下半插后。文件夹顶部窄区插在文件夹前，主体表示移入。展开目录后的插入线要越过其可见子项。空列表也留落点。 |
| 拖到边缘自动滚动 | [sidebar_drag.rs](./OpenArc/Desktop/openarc-shell/src/ui/window/sidebar_drag.rs) · `sidebar_drag_moved`、`autoscroll_speed`、`end_sidebar_drag_extras` | 越靠上下边缘滚得越快，停在左右边缘才切空间。滚动后即使鼠标没动也要重算落点。取消、松手或离开时停止滚动和延时任务。 |
| 横向切空间 | [sidebar.rs](./OpenArc/Desktop/openarc-shell/src/ui/window/sidebar.rs) · `begin_pager_swipe`、`pager_swipe_moved`、`finish_pager_swipe` | 对照横向翻页与纵向滚动如何区分。手势取消后恢复原空间，核对选中标签和列表滚动位置。 |
| 拖入分屏与键盘焦点 | [sidebar_drag.rs](./OpenArc/Desktop/openarc-shell/src/ui/window/sidebar_drag.rs) · `split_candidate` → [split_focus.rs](./OpenArc/Desktop/openarc-shell/src/ui/window/split_focus.rs) · `target` | 在另一标签行中部停留才提示分屏，快速经过时继续排序。分开维护窗格顺序和焦点，切换焦点后让地址栏与快捷键指向同一个页面。 |

**保留 Mugi 的收藏语义。** OpenArc 的文件夹可以收标签。Mugi 把标签拖到收藏树时只存标题和 URL，原标签继续打开。拖入固定区才改变标签的固定状态。两种操作可以共用插入线，松手时分别执行。

**验收** 展开两层目录，拖动同一标签依次经过目录顶部、主体和最后一个子项下方，检查三处提示。再拖到列表底部触发滚动，按 Esc 后移开鼠标，确认没有继续滚动、切空间或写入收藏。

## 08 WebView2 的焦点、扩展和崩溃恢复

[引擎说明](./OpenArc/docs/engine-switching.md) 在 “Windows and Linux: the system's web view” 一节仍记录了一个限制：Windows 不带 Chromium、只靠 GPUI 消息循环时，网页能加载但没有显示。对照本地版本复核。Mugi 已验证过独立显示，保留现有启动路径，按问题单独读 [webview2.rs](./OpenArc/Desktop/openarc-webview/src/webview2.rs)。

- **切页后焦点被抢回** 从 `set_focus` 追到 `focus_after_navigation`，看 `focus_waiting` 如何消费。慢网页加载时按 Ctrl+L 输入中文，等网页加载结束，候选框和光标应留在地址栏。再按 Esc 验证焦点能回到网页。
- **旧控制器回调晚到** 从 `request_controller`、`make_controller` 读到 `set_up` 内的 `live_event!`。标签 ID 可以复用到重建后的页面，每次创建控制器再给一个代次。用 `current(id, generation)` 拦住旧回调，避免旧标题、导航状态或错误覆盖新页面。
- **同一配置下开多个标签** 搜 `set_extensions`、`extension_update`、`apply_extensions`。扩展清单按 profile 管理，隐私窗口另看 `allowsPrivate`。对照测试 `another_page_does_not_request_removing_the_profiles_extensions`。打开第二个标签后，回到第一个标签复测沉浸式翻译，再检查未获隐私授权的扩展没有加载。清单同步和扩展 Popup 布局分开验收。
- **进程退出后能否重试** 从 `ProcessFailed` 追到 [recovery.rs](./OpenArc/Desktop/openarc-webview/src/recovery.rs) 的 `request`、`starting`、`committed`、`lost`。仅对浏览器主动发起、尚未提交的 HTTP(S) GET 自动重试一次。`SourceChanged` 或 `ContentLoading` 可能早于 `NavigationCompleted`。已提交页面、表单、重定向和网页脚本触发的导航都不自动重放。

## 09 先核对 GPUI 版本

[Desktop/Cargo.toml](./OpenArc/Desktop/Cargo.toml) 指向仓库内的 GPUI。[GPUI_COMMIT](./OpenArc/ThirdParty/gpui/GPUI_COMMIT) 记录上游版本，[补丁目录](./OpenArc/ThirdParty/gpui/patches/) 记录额外改动。遇到 Mugi 找不到的方法，先搜补丁名和方法名。尤其留意 `0003-windows-attached-native-views.patch` 和 `0052-erasers-windows-linux.patch`，涉及原生视图与页面覆盖。只做多缺口时，优先复用第 01 节的宿主，把第 06 节的坐标和区域算法接进去。

OpenArc 应用代码与随仓库分发的 GPUI 分别查看 [OpenArc LICENSE](./OpenArc/LICENSE) 和 [GPUI 说明](./OpenArc/ThirdParty/gpui/README.md)。以上为源码阅读记录，Windows 验收项尚未实测。
