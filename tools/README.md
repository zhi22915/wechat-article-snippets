# tools · 工作流辅助脚本

这些脚本是「Rust 实战学习」公众号文章生产流程的配套工具，与文章代码块分开存放。本地绝对路径已脱敏为环境变量占位符，复制到本机后按需设置：

| 变量 | 含义 |
| --- | --- |
| `WORKDIR` | 文章与资源的工作目录 |
| `HOME` | 用户主目录，凭证文件 `~/.wechat_mp.env` 默认组存 `WECHAT_APPID` / `WECHAT_SECRET` |
| `DEFAULT_COVER_PATH` | 默认封面图路径 |

## 脚本清单

| 文件 | 用途 |
| --- | --- |
| `md2wechat.py` | Markdown 转微信内联样式 HTML（样式全内联，微信会过滤 `<style>`） |
| `check_html.py` | 校验生成的 HTML 结构：标题/代码块/表格数量与残留标记 |
| `build_series_archive.py` | 把多篇文章源稿拼成一份归档定稿 Markdown，正文逐字一致 |
| `build_repo_snippets.py` | 按本仓库规范把文章代码块拆成条目 |
| `push_draft.sh` | 单篇推送草稿箱（内联微信 API） |
| `push_series.sh` | 批量推送三篇系列 |
| `push_single_article.sh` | 单篇推送通用模板（token + 封面上传 + 草稿创建） |
| `push_series_shared_cover.sh` | 批量推送四篇系列（封面复用同一 thumb_media_id） |

## 安全提示

推送脚本读取环境变量里的 AppID / AppSecret，请勿把真实凭证写进脚本或提交到仓库。凭证文件放在本机 `~/.wechat_mp.env`，不入库。
