# Android 初始交接
- [x] 独立 Gradle 工程、Compose 启动入口
- [x] 模型、操作协议、页面与缩略图插槽
- [x] 可交互内存 Mock 与契约测试
- [x] 构建、运行验证和 Gemini 交接

## 底栏玻璃与果冻
- [x] 圆形空间键、合并地址与更多、浮层玻璃及降级
- [x] 果冻手势和加载状态、Mock 演示
- [x] 构建、测试、模拟器验收（横拖两帧根部中心固定在 948, 1746）

## 接入真实浏览
- [x] 共享标签操作，教学与真实数据分离，首次完成持久化
- [x] 真实地址解析、空间资料、历史收藏和会话保存
- [x] System WebView、导航、网页回调、预览、手势与设置
- [x] 构建、测试、模拟器真实页面与重启验证
- [x] 系统选择器单选和多选调起及取消、下载确认及取消、网页全屏与系统返回
- [ ] 支持 MULTI_PROFILE 的新版 WebView 上实测登录态隔离、跨空间移动与空间删除
- [ ] 真机实测文件回传和下载落盘（模拟器已验证下载确认、通知权限申请/拒绝静默降级、下载页进度/打开/分享/删除）

## 下载管理
- [x] 独立下载管理页（新标签页右上角下载图标 + 「更多 → 下载」入口，设置中也可进入；移除首页右上角猫剪影与橙点）
- [x] 系统通知检查：按需申请 POST_NOTIFICATIONS，关闭/拒绝时静默下载兜底，页面内显示通知状态与系统通知设置入口
- [x] 模拟器实测下载确认、权限弹窗、DownloadManager 落盘与下载页实时状态（另修复了 WebActions 生命周期初始化时机问题）

## 新标签页
- [x] 书签卡包、域名卡面、网站图标、自动封面、空间记忆
- [x] 顶部搜索、键盘和底栏共用地址栏，滚动停靠
- [x] 最近关闭、设置入口、引导适配与构建验证
- [ ] 按 CARDS.md 实机验收翻卡、不同卡面可读性、键盘和停靠动画

## 首次正式发布 v0.1.0
### 1. 关于页、检查更新与品牌化
- [x] 关于页面（品牌标识、版本号、检查更新、项目主页、开源许可与第三方声明、开发者信息）
- [x] 真实检查更新（独立识别 android-v* Release、语义化版本比较、ABI 资产选择、更新说明、下载 + SHA256 校验 + 系统安装、国内网络镜像回退、完整状态机）
- [x] 品牌化对齐（根目录 icon.png 品牌图标接入启动图标与关于页，UI 图标资源引入并沿用现有设计语言）

### 2. 默认浏览器能力
- [x] Manifest 声明 BROWSABLE http/https 与默认浏览器角色支持
- [x] 外部链接冷启动 / 热启动接收、去重与安全校验、合理进入标签和空间（模拟器实测）
- [x] 设置页显示默认浏览器状态、申请角色 / 跳系统设置、返回后自动刷新（模拟器实测角色申请弹窗与状态刷新）

### 3. 浏览器数据迁移
- [x] 可行性调研：Android 沙箱隔离，第三方无 root 不可直接读 Chrome/Edge/Firefox 私有数据库；Chrome Android 无内置导出 HTML，Edge/Firefox 移动端支持有限；通用可靠途径为 Netscape HTML、Google Takeout（ZIP / HTML / JSON）、通用 JSON/CSV、系统分享
- [x] 解析器：Netscape HTML、Takeout History.json / Firefox JSON 备份 / Chrome Bookmarks.json / 通用 JSON、CSV、Takeout ZIP 流式读取（限制大小防炸弹）
- [x] 迁移 UI：选择目标 Space、SAF 文件选择 / 分享接收 / 粘贴文本、后台解析预览统计、去重、确认导入、结果反馈（书签自动适配艺术卡包，模拟器实测通过）

### 4. 工程整理与发布隔离
- [x] .gitignore、仓库文件清理核对、权限/包名/版本/Release R8 混淆与资源压缩规则、第三方许可核对
- [x] 更新 release.yml 防止 android-v* Tag 触发 Windows 发布；修改 src/updates.rs 不再依赖 `releases/latest`，按 `v*` Tag + Windows Setup.exe 资产筛选（Rust 更新测试 3 项通过）
- [x] 独立 .github/workflows/android-release.yml（android-v* Tag、单测、Release 构建、独立签名与固定证书指纹校验、SHA256SUMS.txt、正式非 prerelease Release 且 `--latest=false`）

### 5. 签名、测试与发布
- [x] 生成独立长期 Release keystore（本地备份在仓库外 `E:\Mugi-keys\android\`，NTFS 权限已限制），配置 GitHub Actions Secrets
- [x] debug 使用独立 `.debug` 包名后缀，避免 debug 签名与正式签名互相覆盖冲突
- [x] 单元测试（36 项全部通过）、Debug/Smoke/Release 构建、apksigner 签名验证、R8 混淆后会话持久化验证、更新解析测试、迁移解析测试、外部链接模拟器测试
- [x] 提交并推送代码到 `main`
- [x] 与用户最终确认版本和发布内容 → 创建并推送 `android-v0.1.0` annotated Tag → 跟进 CI 通过 → 发布正式 Release（`isPrerelease=false`、不抢占全局 `latest`）→ 0.0.9 旧版检查更新下载安装实测跑通

## Android 首版后体验修复
- [x] 网页点按唤起外部应用，处理未安装和自动跳转
- [x] 后台标签休眠、渲染异常恢复与刷新兜底
- [x] 底栏避让网页控件并调整收放条件
- [x] 完整渲染 SVG 卡面
- [x] Jelly 直上滑、松手关闭及回撤取消
- [x] 单测、构建与模拟器回归（39 项单测、Debug、MuMu 独立包验证卡面、网页点击透传、下拉呼出、上滑及超时隐藏、外链 Intent 拦截监测与回退、二次刷新重建、60 秒休眠与唤醒）
- [ ] 真机长时间发热对比与偶发白屏复现

## 地址栏加载进度与 Space 入口
- [x] 接入 WebView 真实进度并沿地址栏圆角绘制蓝色描边
- [x] Space 入口仅保留在新标签页，浏览地址栏加长，适配左右手
- [x] 单测、构建和 MuMu 回归（39 项单测、Debug、本地分段加载网页、55% / 85% 描边及完成淡出、左右手和新标签页布局）

## Android 性能与生命周期检查
- [x] 独立包测启动、静态网页、动态脚本、多标签与后台 CPU / PSS，区分宿主与渲染进程
- [x] 检查 Activity 结束、会话保存、恢复和缓存释放，针对证据修复
- [x] 重跑同场景并记录结果与限制（[实测记录](PERFORMANCE.md)，41 项单测、Debug、Smoke 通过）
- [x] 对照 Fulguris、Lightning、DuckDuckGo、EinkBro 检查后台定时器、内存压力和渲染异常恢复
