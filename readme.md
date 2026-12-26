<img src="docs/mugi.svg" width="100%" alt="Mugi — Browser for Windows" />

**Windows 原生浏览器**　<code>Rust</code> <code>GPUI</code> <code>WebView2</code>　<sub>开发中</sub>

<table>
  <tr>
    <td width="50%"><samp>01 / DARK</samp></td>
    <td width="50%"><samp>02 / LIGHT</samp></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/mugi-dark.gif" width="94%" alt="深色模式下的音乐播放与侧栏控制" title="🐈‍⬛" /></td>
    <td valign="top"><img src="docs/mugi-light.gif" width="100%" alt="浅色模式下的网页滚动与垂直标签栏" title="🐈" /></td>
  </tr>
</table>

## 住在 Mugi 里的猫　<samp>03 / GUMI</samp>

在「设置 → 常规」里领养 Gumi。打开新标签页，移动鼠标逗逗它，按住左键拖动毛线球。开始浏览网页后，它就回到侧栏底部陪你。

<img src="docs/Mugi-Gumi.gif" width="100%" alt="Gumi 在 Mugi 浏览器里的互动演示" title="喵！🐾" />

## 下载　<samp>WINDOWS · X64</samp>

[GitHub Releases ↗](https://github.com/WEP-56/Mugi/releases/latest)　🐾

| 文件 | 用途 |
| --- | --- |
| <samp>Setup.exe</samp> | 安装到当前用户。缺少 WebView2 时联网安装。卸载保留个人数据。 |
| <samp>Portable.zip</samp> | 解压到可写目录，直接运行 <samp>mugi.exe</samp>。保留 <samp>Mugi.portable</samp>，数据写入同目录的 <samp>Data</samp>。需系统已安装 [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。 |

设为默认浏览器　<kbd>Ctrl</kbd> + <kbd>,</kbd> → 默认浏览器 → 设为默认 → 在 Windows 确认 HTTP 和 HTTPS。

<sub>便携版请先选定存放位置。移动程序后需重新注册。加密密码和登录状态依赖 Windows 用户环境。</sub>

## 操作　`CONTROLS`

| 功能 | 操作 |
| --- | --- |
| 独立空间 | `Alt` + `1–9` 切换。各自保留登录状态、标签、收藏和历史。 |
| 新建窗口 | `Ctrl` + `N` 打开普通窗口。各窗口独立管理标签和分屏，同一空间共享登录、收藏和历史。 |
| 无痕浏览 | `Ctrl` + `Shift` + `N` 打开无痕窗口。无痕窗口之间共享临时登录，关闭最后一个后清除站点数据，保留下载的文件。 |
| 扩展 | 在「设置 → 扩展」安装沉浸式翻译、AdBlock 和 Tampermonkey。`Ctrl` + `Shift` + `1 / 2 / 3` 分别打开对应弹窗。 |
| 沉浸式翻译 | `Alt` + `A` 切换译文和原文，`Alt` + `W` 翻译整页，`Alt` + `I` 翻译输入框内容。 |
| 拖放分屏 | 把链接拖到亮起的分屏按钮。当前页留在原位，链接在另一侧打开。 |
| 隐藏侧栏 | `Ctrl` + `S` 收起。拖着链接靠近左缘，直接放进收藏夹或固定区。 |
| 命令栏 | `Ctrl` + `K` 搜索当前空间的标签、收藏和历史。 |
| 迁移 | `Ctrl` + `,` 打开设置，预览并导入书签和历史。 |

## 构建　`BUILD`

Windows x64 · Rustup · MSVC C++ 工具链 · Windows SDK · WebView2 Runtime

```powershell
git clone https://github.com/WEP-56/Mugi.git
cd Mugi
cargo build --release --locked
.\target\release\mugi.exe
```

<details>
  <summary>安装版数据　<samp>LOCAL DATA</samp></summary>

```text
%LOCALAPPDATA%\Mugi\
├── spaces.toml              # 空间索引与偏好
└── spaces\<id>\
    ├── state.sqlite3        # 标签、收藏与历史
    └── webview\             # 站点数据
```



</details>

<sub> 🐱 🐈 🐈‍⬛ 🐾 😺 😸 😹 😻 😼 😽 🙀 😿 😾🐈ฅ^•ﻌ•^ฅ  ฅ^•ω•^ฅ  (=^･ω･^=)(=^ ◡ ^=)  /ᐠ｡ꞈ｡ᐟ\  /ᐠ - ˕ -マ </sub>

---

<sub><a href="LICENSE">MIT License</a>　/　<a href="docs/TODO.md">开发进度</a>　/　参考与致谢　<a href="docs/LICENSE-OpenArc.txt">OpenArc</a> · <a href="docs/LICENSE-ternlet.txt">Ternlet</a> · <a href="assets/browsers/NOTICE.txt">浏览器图标</a></sub>
