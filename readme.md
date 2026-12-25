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

## 操作　`CONTROLS`

| 功能 | 操作 |
| --- | --- |
| 独立空间 | `Alt` + `1–9` 切换。各自保留登录状态、标签、收藏和历史。 |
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
  <summary>本地数据　<samp>LOCAL DATA</samp></summary>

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
