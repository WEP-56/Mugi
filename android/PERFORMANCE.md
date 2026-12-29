# Android 性能和生命周期实测

2026-12-29，MuMu Android 15，x86_64，约 4 GB，1080 × 1920，系统 WebView 110.0.5481.154.1。使用独立 Debug 测试包和本机回环 HTTP 服务，未读写日常会话。以下是一次基线和修复后短窗口采样。不同轮次的 PSS 受共享页、GC 和模拟器环境影响，不能按差值推算节省的物理内存。

## 发现和修复

- 3,000 条书签时，约 260,566 字符的会话会随网页标题变化反复序列化、写入。测试页每 100 ms 修改一次标题，约 5.1 秒共 51 次。原版主进程 CPU 为单核的 37.51%，SharedPreferences 会话值变化 51 次。标题最多每 500 ms 更新到内存，随下一次正常保存落盘后，两次复测分别为 3.98% 和 3.61%，会话值变化均为 0 次。计数是监听到的值变更次数，未测闪存物理写入量。进程突然结束时可能恢复为较早的网页标题。
- 另一个测试每 25 ms 运行约 4 ms 的脚本。移到后台后，渲染进程从原版的 0.42% 降至该轮的 0.00%。回到前台后计数器继续增长。只在 Activity 停止时暂停全局计时器，单个标签切走仍单独暂停。[Android WebView 实现](https://github.com/aosp-mirror/platform_frameworks_base/blob/master/core/java/android/webkit/WebView.java)
- 在原有 3 个活动实例上限和 60 秒后台冻结基础上，系统认定的低内存设备改为 2 个实例和 6 张预览。界面隐藏时缩减缩略图和卡面缓存。收到后台内存压力通知时，提前冻结非当前页。仅模拟了内存回调，未用低内存真机验证。[Android 内存回调](https://developer.android.com/reference/android/content/ComponentCallbacks2)

## CPU 和内存

CPU 以一颗逻辑核为 100%，用主进程累计 CPU 时间和渲染进程 /proc/PID/stat 的用户态、内核态时间差计算。采样窗口通常为 3.4 秒，后台为 7.2 秒。0.00% 表示未测到增量。PSS 单位为 KiB，分别取 Debug.getPss() 和 dumpsys meminfo --local PID。表中保留原始分量。

| 修复后场景 | 主进程 CPU | 渲染 CPU | 主进程 PSS | 渲染 PSS | 活动 WebView |
|---|---:|---:|---:|---:|---:|
| 新标签页 | 0.15% | — | 127766 | — | 0 |
| 静态本地网页 | 0.00% | 0.00% | 88458 | 70877 | 1 |
| 10 个简单标签 | 0.00% | 0.00% | 140880 | 75656 | 3 |
| 当前页高频脚本 | 0.09% | 16.76% | 141736 | 80060 | 3 |
| 同一脚本退后台 | 0.07% | 0.00% | 142150 | 79369 | 3 |
| 返回并停止脚本 | 0.38% | 0.29% | 141049 | 77877 | 3 |
| 关闭 9 个标签 | 0.03% | 0.00% | 137473 | 77734 | 1 |
| Activity 结束，测试进程仍在 | 0.05% | — | 158293 | — | 0 |

关闭页面后渲染进程仍可保留内存。结束 Activity 后 host 已解绑，未观察到对应渲染进程，测试进程仍引用 Activity。该结果无法判断长期泄漏。初次直接查询渲染进程内存时，多次紧随采样发生 code 11 崩溃，改用 --local 后未复现，首轮数据作废。

## 启动、退出与异常

- 进程不存在时从 Launcher 启动，恢复 4 个本地标签，原测试服务已停止。ActivityTaskManager 的 Displayed 分别为 1543、1306、703 ms，中位数 1306 ms。仅表示首帧，不含网络可交互时间。每次只创建 1 个 WebView。强制停止后未查到测试包关联进程。
- 同进程结束再打开，2 个标签及最后一条书签均恢复。在单独的批量测试中，加入 10,000 条书签后立即新建标签、再收藏一次并结束 Activity，恢复了 2 个标签及 10,001 条书签。没有模拟强杀写入中的进程。
- 模拟后台内存回调，活动实例从 3 降至 1，当前页实例保持不变。在后台主动终止独立测试包的渲染进程，实例数保持 0，返回前台恢复到原页。15 秒内第二次终止后进入 INTERRUPTED，未继续重建，手动重试后加载进度回到 100%。这只验证了渲染进程退出，无法覆盖进程仍在但画面空白的情况。

## 上游对照

- [Fulguris 的前台恢复](https://github.com/Slion/Fulguris/blob/4bd2882df737315c06d6f78baa2c4464dafe644a/app/src/main/java/fulguris/view/WebPageTab.kt#L212-L227)和[会话保存](https://github.com/Slion/Fulguris/blob/4bd2882df737315c06d6f78baa2c4464dafe644a/app/src/main/java/fulguris/browser/TabsManager.kt#L105-L116)将已冻结的标签留到前台才实例化。Mugi 保持按需恢复，进程间只恢复 URL、顺序及空间等数据。
- [Lightning 的标签池](https://github.com/anthonycr/Lightning-Browser/blob/48b027b6c16a5faff5890925b3dbb7b270b45eb4/app/src/main/java/acr/browser/lightning/browser/tab/TabsRepository.kt#L52-L70)和[延迟初始化](https://github.com/anthonycr/Lightning-Browser/blob/48b027b6c16a5faff5890925b3dbb7b270b45eb4/app/src/main/java/acr/browser/lightning/browser/tab/TabAdapter.kt#L160-L185)把活动实例与标签记录分开。Mugi 沿用现有缓存，保留独立空间的 Profile 边界。
- [DuckDuckGo 的异常处理](https://github.com/duckduckgo/Android/blob/a6bc491bc06cf7b5b057db24ade62796196001c8/app/src/main/java/com/duckduckgo/app/browser/BrowserWebViewClient.kt#L995-L1015)区分进程崩溃和系统回收，[恢复逻辑](https://github.com/duckduckgo/Android/blob/a6bc491bc06cf7b5b057db24ade62796196001c8/app/src/main/java/com/duckduckgo/app/browser/BrowserTabViewModel.kt#L4615-L4624)提供可操作的错误状态。Mugi 记录不含 URL 的退出原因，连续退出提供手动重试。
- [EinkBro 的恢复策略](https://github.com/plateaukao/einkbro/blob/ff75fb3435a4b8cdc6e800dd834320bea2bb4d17/app/src/main/java/info/plateaukao/einkbro/activity/delegates/TabManager.kt#L357-L449)区分当前页、后台页和连续崩溃。[生命周期处理](https://github.com/plateaukao/einkbro/blob/ff75fb3435a4b8cdc6e800dd834320bea2bb4d17/app/src/main/java/info/plateaukao/einkbro/activity/BrowserActivity.kt#L975-L1069)覆盖全局定时器恢复和内存压力。Mugi 采用 15 秒重试窗口，避免后台反复拉起。

真机仍需验证长时间耗电、温升、媒体或文件选择往返、低内存设备及偶发白屏。以上数据不能外推到视频站或大型聊天网页。
