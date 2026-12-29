# Mugi Bookmark Artworks

93 张独立艺术卡面（全 SVG），供 Mugi Browser 书签卡面素材使用。不是网站 UI、设备样机或卡夹，也不包含任何客户端代码。

## 规格
- 画布均为 1600 × 900，viewBox 为 0 0 1600 900；16:9；满铺不透明底色。
- 左侧 40%（x < 640）完全纯色，文字可在 x=100 到 640 之间布局。左侧 45% 文字预留区域允许靠右边缘少量艺术侵入。
- 不含额外标题、域名、序号、圆角、阴影和纸张纹理；标志内在字母或字形除外。
- 无外部字体、网络链接引用、脚本、外链图像；不设复杂渐变。
- 所有 SVG 直接与 manifest.json 放在同一目录。预览中的名字/域名是展示用叠字，绝未写入素材。

## 索引
manifest.json 为 JSON 数组，每项包含 id、name、domains、artwork、background、foreground、secondary。category、source、design 和个别 license/attribution 是补充信息，不要求客户端使用。若未来有域名匹配需求，应使精确/更具体的域名优先于通用父域；不要用无边界的字符串后缀匹配。Google Maps 附有可选 url_prefixes，原因是 google.com/maps 是路径而非域名。未实现任何匹配算法。

## 覆盖
- ai: 8
- cloud: 5
- commerce: 5
- community: 3
- design: 6
- developer: 14
- education: 3
- email: 3
- finance: 1
- gaming: 6
- knowledge: 3
- live: 1
- maps: 1
- music: 4
- news: 4
- podcast: 1
- productivity: 4
- search: 5
- social: 9
- tools: 1
- video: 6

## 来源和许可
每张卡的原标志来源见 manifest 的 source。图形为基于品牌识别资源的非官方收藏卡设计；并不代表与相关品牌有任何合作关系。标志、名称和商标权归各自权利人，不能将整套品牌资产统称为 CC0 或 MIT；正式随浏览器再分发前，请核对品牌使用规范和单项权利。提供素材用于设计预览与集成，不宣称品牌已经授权。

- Simple Icons（具体版本见 source）：集合许可 CC0 1.0，单项标志本身的许可和品牌规则可能不同。附其 LICENSE 与 DISCLAIMER。
- LobeHub icons-static-svg 1.107.0：包声明 MIT；品牌标志仍归其权利人。
- Iconify Logos：见具体条目来源。
- Wikipedia：基于 Wikimedia Foundation 的 Wikipedia-logo-v2.svg，Version 1 by Nohat (concept by Paullusmagnus)；改编为三色印刷、大比例裁切，保留 CC BY-SA 3.0。https://creativecommons.org/licenses/by-sa/3.0/ 。商标权独立。
- CodePen：Font Awesome Free brands，Fonticons, Inc.，原图 CC BY 4.0；做了放大、裁切和双色平面重构。https://creativecommons.org/licenses/by/4.0/ 。
- JD.com：参考其官方 favicon 的 Joy 狗标志进行简化矢量重绘，并非声称原版官方 SVG。
- 其他官网及 Wikimedia 来源见条目。

## 附件
previews/ 内有 3 张精选高清总览和各组全量图谱；QA 报告记录尺寸、透明度、左侧纯色、主次文字对比度等检查。未在实际 Mugi 客户端测试。
