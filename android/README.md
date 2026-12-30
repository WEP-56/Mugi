# Mugi Android

Kotlin、Compose 和系统 WebView。用 Android Studio 打开本目录，使用 JDK 17、SDK 36 和自带的 Gradle Wrapper。最低 API 29。

```powershell
.\gradlew.bat :app:assembleDebug :app:testDebugUnitTest
adb -s 127.0.0.1:5555 install -r app/build/outputs/apk/debug/app-debug.apk
adb -s 127.0.0.1:5555 shell am start -W -n dev.mugi.browser.debug/dev.mugi.browser.MainActivity

本地日常调试使用 `.debug` 后缀包名（debug 签名），与正式 Release（正式签名，`dev.mugi.browser`）互不覆盖冲突，可并存安装。正式版本 Tag 格式为 `android-vX.Y.Z`，`versionCode` 遵循 `major*10000 + minor*100 + patch`。
```

## 教学与日常

首次进入使用独立的 MockBrowser 和 MockContent。完成或跳过后进入真实会话。在设置里点“重新练习手势”会重新创建演示数据，退出时回到原有网页。普通页面、教学页面共享 Compose 界面和 SessionActions。原型保存在 minimalist-android-browser-preview。

主代码在 [dev/mugi/browser](app/src/main/java/dev/mugi/browser) 下。

- MainActivity 负责切换会话。live/LiveBrowser 处理状态，live/WebContent 管理当前 Activity 中的 WebView 和缩略图，live/WebTab 接收网页回调。
- 新建后台标签在首次切换时加载。切走的网页立即暂停，后台闲置 60 秒后保存导航状态并释放，最多保留 3 个 WebView 实例，另保留最近 12 份导航状态和 18 张缩略图。系统标记的低内存设备最多保留 2 个实例和 6 张缩略图。退后台会暂停全局计时器，收到内存压力回调时可提前冻结后台标签。详见[性能与生命周期实测](PERFORMANCE.md)。进程重启后从本地恢复标签 URL、顺序、空间、设置及分空间的书签、历史、最近关闭。网页表单、滚动位置和完整前进后退栈不跨进程保证。
- Space 切换与管理入口位于新标签页。浏览时地址栏用蓝色描边显示 WebView 的加载进度，收起后 Jelly 贴在屏幕侧边，只露出半颗小球。手指在网页上向下滑，小球先弹出，再变回完整 Jelly，最后显示地址栏。松手停在最近一档，上滑或闲置 3 秒反向收起。贴边时仍可从半球直接操作标签。关闭“滚动时收起按键”可常驻。页面异常时，5 秒内刷新两次可重建当前 WebView，未保存的输入和页内导航栈可能丢失。
- 日常空间使用系统默认 Profile。额外空间依赖 AndroidX WebKit 的 MULTI_PROFILE 运行时检测。旧内核限制新建空间，避免混用登录信息。移到另一空间后使用目标 Profile 重新加载网址。
- 设置里的清除操作只移除当前空间的历史与最近关闭。广告过滤使用内置域名列表。系统下载需要用户确认，不传 WebView 的 Cookie，不支持 blob URL 和依赖登录态的下载。
- 下载使用系统 `DownloadManager` 保存到公共 `Download/` 目录。下载管理页（新标签页右上角下载图标或底栏「更多 → 下载」）可查看进度、取消、重试、打开、分享与删除文件，并管理下载通知。Android 13+ 首次下载需要通知权限时按需申请 `POST_NOTIFICATIONS`；用户拒绝或关闭通知时改用 `VISIBILITY_HIDDEN` 静默下载（依赖普通权限 `DOWNLOAD_WITHOUT_NOTIFICATION`），下载页仍能正常追踪进度。

## 工具箱与分享

- 浏览时点「更多 → 工具箱」，下拉或点外部关闭。第一排提供页内查找、分享、复制网址、生成二维码和扫一扫。第二排提供桌面版、广告过滤、自动收起、左右手切换和相册识码，前四项沿用全局设置。
- 新标签页右上角也能扫码。使用 ZXing 本地识码，只有打开相机扫码才申请相机权限。也可从相册选图、分享图片到 Mugi 或长按网页图片识码。识别出的 HTTP(S) 地址须确认后才打开。
- 长按链接可复制、分享、收藏、前台或后台打开。有其他可用空间时，可在目标空间新建标签打开链接。
- 长按网页图片可识码、复制、分享和保存。具有 HTTP(S) 地址的图片可在新标签打开或通过系统下载保存原图。复制、分享和识码使用当前页面完整可见的图片区域，输出静态画面。内嵌图片无独立网址时可将可见画面保存到相册。跨框架、画布和未完整显示的图片可能无法识别。

## 离线系统交互测试

以下构建仅在显式传入 mugiSmoke 时启用，使用独立包名和本地 HTML，不访问真实会话。可手动测试文件单选和多选、下载确认、网页全屏与返回。测试下载时点取消，测试地址使用保留域名。

```powershell
.\gradlew.bat :app:assembleSmoke -PmugiSmoke
adb -s 127.0.0.1:5555 install -r app/build/outputs/apk/smoke/app-smoke.apk
adb -s 127.0.0.1:5555 shell am start -W -n dev.mugi.browser.smoke/dev.mugi.browser.live.SmokeActivity
```
