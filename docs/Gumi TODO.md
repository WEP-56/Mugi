# Gumi 开发清单

- [x] 固定 [PawCursor](https://github.com/miniongk/PawCursor/tree/c3ba27620de2fee0ee185be4b52a94fc60deb681) 源码，保留 MIT 声明。上游 build.ps1 -Test 通过并导出 680 帧，含 7 花色、16 状态、3 种击掌、11 音效事件。
- [x] 核对 Renderer → Kitten.Step → Pursuit / Footwork / Moves → Cat.Solve → Surface / Fur → Accents。保留原投影、尺度和时间单位。去掉桌面置顶、全局监听和系统光标替换。
- [x] 移植姿态、步态、动作、追踪与行为决策。
- [x] 移植 IK、尾巴、深度、轮廓、光照、阴影、七花色与抗锯齿。
- [x] 移植装饰效果与毛线球。
- [x] 对比原版动作与渲染，记录偏差。
- [x] GPUI 单实例、帧调度、输入与资源回收。
- [x] 引导领养、设置、开关和持久化。
- [x] 新标签页大范围活动，保留快捷输入，限制在原生界面内。
- [x] 侧栏底部独立空间，标签、媒体、下载让位。
- [x] 在便携版和安装版清单里附带上游许可，见 `gumi/LICENSE-PawCursor`。
- [x] 构建、自动化回归、Windows 单屏 96 DPI 窗口验证和短时进程采样。
- [ ] 在多屏上实测 125% 至 200% DPI 切换、媒体与下载同时展开时的小窗口布局。
- [ ] Release 长时间观察 CPU、显存和纹理回收。对照关闭 Gumi 的同一场景。

## 原版对照

上游 `Desktop.cs` 的测试输入在 `gumi/tests/replay.rs` 中复现。原版和 Rust 跑同一条 680 帧轨迹，状态逐帧一致，左、右、双爪分别在第 69、88、110 帧接触。额外记录位置、朝向、左前爪、左后爪、尾巴和叫声强度，逐帧最大绝对误差小于 1e-12。坐下时对几乎相同的脚掌受力保留原遍历顺序，避免浮点误差改变先迈哪只脚。

按 251×251、1.16 倍、预乘 RGBA 对照。451 帧中所有像素的各通道绝对差都不超过 5，其余帧主要差在装饰层。原版 GDI+ 的文字、泡泡、星星、爱心和线条在 Rust 里用 tiny-skia 重绘，MEOW 和 Z 使用矢量笔画。没有追求系统字体逐像素一致。原版的音效、桌面悬浮窗、全局按键、系统指针替换不接入浏览器。

## 复测

- `cargo build --locked` 和 `cargo test --locked` 检查 Mugi。
- `cargo test --locked --release --manifest-path gumi/Cargo.toml --target-dir target/gumi` 运行 Gumi 的 5 项测试。可把 GUMI_FRAMES 指向已有空目录，导出原始 .rgba 文件。
- `python qa/setup_smoke.py` 使用临时配置，检查引导、领养、重启、网页和重新引导。实窗另测了设置中关闭、Ctrl+T 对应的新建标签页入口、返回后 WebView2 恢复可见。
- 开发构建短采样，1260×800 空白页，12 秒内 Mugi 主进程私有内存约 62.2 MiB。按单核 100% 计算，2 秒间隔 CPU 样本为 14.1% 至 26.6%，最小化后约 1.6%。这是整进程的阶段性数据，没有测出猫的独立增量。
