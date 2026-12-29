<img src="docs/mugi.svg" width="100%" alt="Mugi — Browser for Windows" />

**Mugi 浏览器**　<code>Rust · GPUI · WebView2</code>（Windows）　<code>Kotlin · Compose · WebView</code>（Android）　[Releases ↗](https://github.com/WEP-56/Mugi/releases)　[Android 专区 ↓](#mugi-android)　[English](README.en.md)

首次引导可选择简体中文或 English。之后也可以在「设置 → 常规 → mugi界面语言」随时切换，不影响 WebView2 的网页语言。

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

## 把几个网页放进一个标签　<samp>03 / SPLIT VIEW</samp>

左边读文档，右上看代码，右下留给运行结果。Mugi 把这三页收进一个**复合标签**。切去看别的网页，再点回来，布局还在。每组最多放四页。

<img src="docs/split-layouts.svg" width="100%" alt="分屏布局示意，从左右两栏，到左一右二，再到四格。把同一个问题交给三家助手时，三个网页并排打开。" />

- **拖到边缘，增加一页。** 把标签或链接拖到网页的上、下、左、右边缘，在对应位置松手。拖到中央可以替换当前页，原来的页面留在侧栏。
- **想专心看一页？** 点分屏按钮，选择「聚焦当前页面」，看完再选「恢复分屏」。拖动分隔线调整大小，也可以一键「恢复均分」。
- **只关其中一页。** 点侧栏子标签右侧的 ×。想把它留作独立标签，右键选「移出分屏」。
- **下次接着用。** 在分屏菜单里选「保存为组合」，以后从收藏夹就能重新打开这组网页。

## 搜索与提问　<samp>04 / SEARCH &amp; ASK</samp>

按 <kbd>Ctrl</kbd> + <kbd>L</kbd> 编辑地址，或按 <kbd>Ctrl</kbd> + <kbd>K</kbd> 在新标签里搜索。平时照常用默认引擎，输入 `@` 才会看见选择器。

试试输入 `@bd`，按 <kbd>Tab</kbd>，百度的图标和名称会收进一枚小胶囊。接着输入关键词，按回车。输入框为空时，按 <kbd>Backspace</kbd> 就能取消选择。也可以直接输入 `@bd 敦煌壁画` 后回车。

| 用途 | 快捷指令 |
| --- | --- |
| 搜索网页 | `@g` Google · `@b` Bing · `@d` DuckDuckGo · `@bd` 百度 |
| 向 AI 提问 | `@gpt` ChatGPT · `@cl` Claude · `@grok` Grok · `@p` Perplexity · `@cop` Copilot |
| 更多 AI 入口 | `@ai` Google AI Mode · `@ms` 秘塔 AI · `@felo` Felo AI · `@notion` Notion AI |

### 一个问题，三栏对照

在「设置 → 常规」打开「地址栏 AI 提问」和「`@all` 三屏提问」，按**左、中、右**的顺序选好三家助手。回到地址栏，输入下面这行并按回车。

```text
@all Rust GPUI 如何实现窗口阴影？
```

Mugi 会保留原来的标签，另开一组三栏分屏，用同一个问题打开你选的三个网站。按 <kbd>Alt</kbd> + <kbd>F6</kbd> 可以在三栏之间切换。

<sub>三屏提问默认关闭。AI 入口直接使用网站网址，无需安装扩展或填写 API Key。部分网站需要登录或确认发送。问题会写入网址，可能保留在浏览历史中。</sub>

### 给常用网站配一条指令

在「设置 → 常规 → 自定义搜索」点「添加网站」，填入名称、指令和网址模板。把网址里的搜索词换成 `%s` 即可。比如添加下表中的第一行后，在地址栏输入 `@gh gpui` 就能直接搜索 GitHub。自定义网站也可以设为默认搜索引擎。

<details>
<summary>展开查看五个可复制的网址模板</summary>

| 名称 | 指令 | 网址模板 |
| --- | --- | --- |
| GitHub | `gh` | `https://github.com/search?q=%s` |
| YouTube | `yt` | `https://www.youtube.com/results?search_query=%s` |
| 哔哩哔哩 | `bili` | `https://search.bilibili.com/all?keyword=%s` |
| 知乎 | `zh` | `https://www.zhihu.com/search?type=content&q=%s` |
| 中文维基百科 | `wiki` | `https://zh.wikipedia.org/w/index.php?search=%s` |

</details>

## 住在 Mugi 里的猫　<samp>05 / GUMI</samp>

在「设置 → 常规」里领养 Gumi。打开新标签页，移动鼠标逗逗它，按住左键拖动毛线球。开始浏览网页后，它就回到侧栏底部陪你。

<img src="docs/Mugi-Gumi.gif" width="100%" alt="Gumi 在 Mugi 浏览器里的互动演示" title="喵！🐾" />

## 下载　<samp>WINDOWS · X64</samp>

[Windows 发布列表 ↗](https://github.com/WEP-56/Mugi/releases?q=windows&expanded=true)　🐾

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
| 拖放分屏 | 拖到网页边缘增加分屏，拖到中央替换页面。也可用 `Ctrl` + `Shift` + `+` 打开分屏选择器。 |
| 隐藏侧栏 | `Ctrl` + `Shift` + `S` 收起。拖着链接靠近左缘，直接放进收藏夹或固定区。 |
| 网页另存为 | `Ctrl` + `S` 保存当前网页。 |
| 命令栏 | `Ctrl` + `K` 搜索当前空间的标签、收藏和历史。 |
| 迁移 | `Ctrl` + `,` 打开设置，预览并导入书签和历史。 |

## Mugi Android　<samp>ANDROID</samp>

独立的 Kotlin 与 Jetpack Compose 客户端，使用 Android System WebView。首次打开有一分钟交互式手势教学（演示数据与日常浏览完全隔离）。

<table>
  <tr>
    <td width="42%" valign="top">
      <img src="docs/Mugi-Android.gif" alt="Mugi Android 果冻魔法键、流动地址栏与空间切换演示" title="Mugi for Android" width="294"/>
    </td>
    <td valign="top">
      <ul>
        <li><strong>Jelly 果冻魔法键</strong>：单击切换最近标签，横拖连续选择（支持边缘自动巡航），拖到一半上滑关闭、下拉新建、长按进入标签管理。</li>
        <li><strong>Space 空间系统</strong>：每个空间拥有独立的书签、历史、标签页；系统 WebView 支持独立 Profile 时，登录状态也彼此隔离。</li>
        <li><strong>流动地址栏</strong>：新标签页在顶部，输入时移到键盘上方，浏览时融合进底栏；左右拖动前进后退，上拉刷新。</li>
        <li><strong>艺术书签卡包</strong>：内置 93 张艺术卡面，未收录的网站自动生成专属配色卡面，每个空间记住自己的正面卡片。</li>
        <li><strong>默认浏览器与数据迁移</strong>：支持申请系统默认浏览器角色、外部链接直接唤起；可从其他浏览器导出的 HTML / Google Takeout ZIP / JSON / CSV 导入书签和历史（沙箱限制下不直接读取其他浏览器私有数据库，也不做虚假的「一键迁移」）。</li>
        <li><strong>独立版本与检查更新</strong>：Android 使用 <code>android-v*</code> Tag 与独立版本号（首个正式版 <code>v0.1.0</code>），「设置 → 关于 Mugi」中检查更新、校验 SHA-256 后由系统安装器安装，不自动下载安装。</li>
      </ul>
    </td>
  </tr>
</table>

最低支持 Android 10（API 29）。下载见 [Android Releases ↗](https://github.com/WEP-56/Mugi/releases?q=android&expanded=true)。详细说明与构建命令见 [android/README.md](android/README.md)。

## 笔记（仅Windows）

点归档旁的笔记按钮打开文档列表。浏览单个网站时按 `Ctrl + Shift + M` 新建并排笔记，选中网页文字后点「引用」。同一主域名下的标签共享笔记标记。也可独立打开整页笔记。普通空间共用本地文件，无痕窗口不显示笔记。

在「设置 → 记事本」中可以关闭这项实验性功能、按扩展名选择编辑或阅读模式，也能注册 Windows「用 Mugi 打开」。拖入 .md、.markdown、.mdown 或 .mdx 文件即可原地编辑。Quiet 富文本 XML 保留在笔记库内。

感谢 [s1dashu 的 Quiet](https://github.com/s1dashu/quiet-md)。Mugi 笔记移植了 Quiet 的原生编辑器、阅读视图与文档引擎。[MIT 许可证](docs/LICENSE-Quiet.txt) · [第三方声明](docs/Quiet-NOTICES.txt)

## 构建　`BUILD`

Windows x64 · Rustup · MSVC C++ 工具链 · Windows SDK · WebView2 Runtime

```powershell
git clone https://github.com/WEP-56/Mugi.git
cd Mugi
cargo build --release --locked
.\target\release\mugi.exe
```

Android · JDK 17 · Android SDK 36

```powershell
cd android
.\gradlew.bat :app:assembleDebug :app:testDebugUnitTest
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

<sub><a href="LICENSE">MIT License</a>　/　<a href="android/README.md">Android 文档</a>　/　<a href="https://github.com/WEP-56/Mugi/issues">问题反馈</a>　/　参考与致谢　<a href="docs/LICENSE-OpenArc.txt">OpenArc</a> · <a href="docs/LICENSE-ternlet.txt">Ternlet</a> · <a href="assets/browsers/NOTICE.txt">浏览器图标</a> · <a href="https://simpleicons.org/">Simple Icons</a> · <a href="docs/LICENSE-LobeHub.txt">LobeHub</a></sub>
