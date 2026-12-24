> 本文档内容指向：example\ternlet
> 文档建立目标是为了放置从零造轮子。

# Mugi 从 Ternlet 借什么

把本文件放在 **Ternlet 克隆目录根部**，与 [Cargo.toml\](./Cargo.toml) 同级。链接以这个目录为基准，外层文件夹改名也能用。对照 [ThomasRohde/ternlet](https://github.com/ThomasRohde/ternlet) 的 workspace 1.27.1，按函数名定位，行号随提交变化。

Mugi 已跑通过中文输入、贴靠布局和沉浸式翻译。第一刀建议只换弹窗的覆盖方式。保留现有窗口、扩展配置和 WebView2 控制器，方便确认移动窗口时的卡顿究竟改善了多少。

## 01 让菜单盖住真实网页

| 顺序 | 文件与搜索词 | 读什么 |
| --- | --- | --- |
| 1 | [crates/app/src/webview_element.rs\](./crates/app/src/webview_element.rs) · `paint` | GPUI 在绘制时拿到网页布局。位置和尺寸分别乘当前窗口的缩放因子、取整，再把物理像素矩形传给宿主。单网页先看 `set_bounds` 分支。 |
| 2 | [crates/app/src/browser/chrome/mod.rs\](./crates/app/src/browser/chrome/mod.rs) · `chrome_overlay`、`set_chrome_popup(None)` | 同时看显示与撤销。弹窗退出后必须还原网页区域，否则会留下无法点击的空洞。 |
| 3 | [crates/app/src/browser/chrome/address.rs\](./crates/app/src/browser/chrome/address.rs) · `popup_cutout` | 用铺满弹窗的 canvas 量出最终位置。与网页共用父窗口客户区坐标，圆角半径也要换算。留意末尾的 `inset(px(-1.))`。 |
| 4 | [crates/webview-host/src/lib.rs\](./crates/webview-host/src/lib.rs) · `set_chrome_popup`、`arrange_planes` | 顺着宿主找到网页所在的裁剪父窗口。弹窗变化只更新裁剪区域，保留网页控制器。 |
| 5 | [crates/webview-host/src/viewport.rs\](./crates/webview-host/src/viewport.rs) · `Viewport::new`、`arrange` | 创建应用自己持有的子窗口。用 `CombineRgn` 的 `RGN_DIFF` 从网页矩形减去弹窗区域，交给 `SetWindowRgn`。缺口露出下层 GPUI，鼠标也能落到菜单上。 |

**移植时一起带走的细节**

- 保留布局缓存。网页矩形与缺口都没变化时跳过重复设置。移动顶层窗口时，客户区内相对位置通常不变。
- 保留 GDI 资源所有权处理。设置成功后系统接管 region，失败时调用方释放。临时 hole 在合并后单独释放。
- 当前接口是 `Option<Cutout>`，只描述一个缺口。多级菜单同时展开时，逐个减去实际区域。直接取大包围盒会把菜单之间的网页也挖掉。
- **网页外框仍为矩形。** `CreateRoundRectRgn` 画的是缺口。Lino 遇到的网页圆角锯齿和半透明阴影仍需单独验证。先用实色菜单检查边缘。

**验收** 在滚动的网页上打开菜单，拖动窗口并伸缩侧栏。检查菜单内可点、外侧网页可滚、Esc 后原位置可点。跨不同缩放屏幕再做一次，特别看右下角偏移。若仍卡顿，先对照同一帧的网页矩形和缺口坐标。

## 02 从窗口追到网页

| 想做的事 | 源码入口 | Mugi 可以借的部分 |
| --- | --- | --- |
| 启动与窗口恢复 | [crates/app/src/main.rs\](./crates/app/src/main.rs) · `main` → [crates/app/src/placement.rs\](./crates/app/src/placement.rs) · `capture`、`restore`、`fit` | 看窗口创建与恢复范围。拔掉副屏再启动，确认普通窗口仍能移回可见区域。跳过 MCP 子进程分支。 |
| 创建浏览器宿主 | [crates/app/src/browser.rs\](./crates/app/src/browser.rs) · `init_webview_host` → [crates/webview-host/src/lib.rs\](./crates/webview-host/src/lib.rs) · `WebViewHost::new` | 看 HWND、用户数据目录和事件接收端如何传递。COM 对象留在 UI 线程，GPUI 前台任务接收 `HostEvent`，回到 `handle_host_event` 更新状态。 |
| 焦点与输入法 | [browser.rs\](./crates/app/src/browser.rs) · `focus_url_bar` → [address.rs\](./crates/app/src/browser/chrome/address.rs) · `address_key`，对照 [宿主\](./crates/webview-host/src/lib.rs) · `focus_host_window`、`focus_page` | 追 Ctrl+L、Esc、切标签三条路径。中文候选框打开时按 Enter，确认只上屏一次，避免误导航。 |
| F11 与视频全屏 | [crates/app/src/browser/fullscreen.rs\](./crates/app/src/browser/fullscreen.rs) · `page_changed`、`leave_fullscreen` | 读文件末尾的嵌套全屏测试。先 F11 再进视频全屏，退出视频后仍保留 F11。 |

## 03 把横排标签换成 Mugi 的垂直树

先看 [crates/app/src/browser.rs\](./crates/app/src/browser.rs) 的 `open_tab`、`switch_tab`、`dispose_tab`。界面行只保存稳定的标签 ID，操作触发时再查当前标签。这样拖动排序后，菜单仍能关掉点选的那一页。

| 功能 | 相对路径与入口 | 取舍 |
| --- | --- | --- |
| 切换与固定 | [browser.rs\](./crates/app/src/browser.rs) · `toggle_pin_tab`、`switch_tab` → [宿主\](./crates/webview-host/src/lib.rs) · `set_active_tab` | 看前后两个标签的布局更新和焦点交接。固定标签继续保有标签身份。 |
| 标签布局 | [crates/app/src/browser/chrome/tabs.rs\](./crates/app/src/browser/chrome/tabs.rs) · `pin_slot`、`tab_audio_control` | 借固定分组、音频状态与事件处理。横向宽度分配留给上游，Mugi 按行高计算插入点。 |
| 内外拖放 | [drag.rs\](./crates/app/src/browser/chrome/drag.rs) · `destination`、`permitted_transfer` 和 [ole.rs\](./crates/app/src/browser/chrome/ole.rs) · `read_offer`、`DragOver`、`Drop` | 分开看应用内排序与 Windows 外部拖入。分别试网页链接拖进收藏树、外部 URL 拖进地址栏。跨窗口拆合另行验证。 |
| 关闭与撤销 | [close.rs\](./crates/app/src/browser/chrome/close.rs) · `next_close` → [宿主\](./crates/webview-host/src/lib.rs) · `request_page_close` → [browser.rs\](./crates/app/src/browser.rs) · `dispose_tab`、`reopen_closed_tab` | 区分请求关闭和释放资源。用有未保存表单的页面测试取消关闭，跳过 Agent 任务确认逻辑。 |
| 重启恢复 | [browser.rs\](./crates/app/src/browser.rs) · `save_session`、`startup_tabs` 和 [session.rs\](./crates/app/src/browser/chrome/session.rs) · `SessionWriter` | 看连续切换时如何合并写入、退出前如何完成最后一次保存。恢复时核对固定顺序、当前页和隐私标签排除。 |

**内存问题要单测。** 此版宿主文件里没找到 `TrySuspend`。切走、挂起、销毁分别记录控制器数量与进程占用，别把隐藏页面当成已回收。另一个容易找错的文件是 [browser/lifecycle.rs\](./crates/app/src/browser/lifecycle.rs)，那里管的是 Agent 会话。

## 04 收藏、地址栏与数据

- **收藏树** 先读 [crates/app/src/favorites.rs\](./crates/app/src/favorites.rs) 的 `execute`、`matches_folder`、`merge_imported`，再看 [chrome/bar.rs\](./crates/app/src/browser/chrome/bar.rs) 的 `insertion`、`is_url_bookmarked`。Mugi 只把文件夹和书签放进树里，展开文件夹不创建 WebView，点击书签走 `open_tab`。关闭标签不删除收藏。
- **地址栏补全** 从 [crates/app/src/url_suggest.rs\](./crates/app/src/url_suggest.rs) 的 `predict` 读到 `frecency` 和 `dedupe_key`。保留路径大小写不同的测试，再接 [browser.rs\](./crates/app/src/browser.rs) 的 `move_omnibox_selection`、`cancel_omnibox`。输入变化后按 Enter，确认不会提交上一次选中的旧结果。
- **配置隔离** 对照 [crates/app/src/storage.rs\](./crates/app/src/storage.rs) 的 `profile_dir`、`session_path_for_profile` 与宿主初始化传入的用户数据目录。若沿用 Mugi 的 SQLite + TOML，借用数据分区思路即可。用两个配置打开同一网站，分别核对登录态和历史。
- **扩展** [crates/app/src/extensions.rs\](./crates/app/src/extensions.rs) 处理 Ternlet 自有包、授权和站点视图。这里不能证明 Chrome 扩展兼容性。保留 Mugi 已验证过的沉浸式翻译加载路径，改完裁剪后复测扩展弹窗与翻译。

## 05 复制前看依赖

[应用清单\](./crates/app/Cargo.toml) 使用 gpui-kit。若继续用 gpui-component，优先搬数据、事件和 Win32 逻辑，界面组件按 Mugi 现有写法接入。[宿主清单\](./crates/webview-host/Cargo.toml) 仍引用 `ternlet-help`、`webmcp-bridge-js` 和 `webmcp-protocol`，连标签 ID 和桥接配置也涉及协议类型。只改弹窗时，从 viewport 和坐标换算开始，避免整包引入。

复制或改编上游代码时，保留 LICENSE 中的原版权声明和 MIT 许可全文。本文依据源码静态阅读，验收步骤供 Windows 实机复测。