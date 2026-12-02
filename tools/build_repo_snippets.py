#!/usr/bin/env python3
# 来源：公众号「Rust 实战学习」文章配套工作流脚本
# 用途：按 wechat-article-snippets 规范把文章代码块拆成条目
# 说明：本地绝对路径已脱敏为环境变量占位符，使用前按本机情况设置。

"""把「Rust 实战学习」文章里的代码块，按 wechat-article-snippets 仓库规范拆解。

- 12 篇源稿（排除两份归档定稿，避免代码块重复）
- 每篇一个 articles/YYYY-MM-DD-slug/ 条目
- 每段代码块一个 snippets/NN-name.ext 文件
- 生成带 YAML front matter 的 README.md
- 生成 INDEX.md 总索引
"""
import os, re, shutil

SRC = "${WORKDIR}"
DST = "/tmp/wechat-article-snippets"
REPO = "https://github.com/zhi22915/wechat-article-snippets"

# (源稿, 目录slug, 推送标题, 推送日期, media_id, tags)
ARTICLES = [
    ("rust-memory-backpressure-cn.md", "2026-11-24-memory-backpressure",
     "90% 的 Rust 内存问题，都栽在这两个隐藏陷阱上", "2026-11-24",
     "Axz7oK7Ps88dKtS7yaXR4T44S5tvW4sjKt4cp53k5T6_NvrrERSTPNqfuFWSDFSB",
     ["rust", "性能优化", "内存管理", "jemalloc"]),
    ("rustfs-mimalloc-1-integration.md", "2026-11-27-rustfs-mimalloc-integration",
     "RustFS 把 mimalloc 装进对象存储的四个关键设计", "2026-11-27",
     "Axz7oK7Ps88dKtS7yaXR4YByIqg8lFVBaPov9_HszRv5X4ejq09DGf34VJsQKXxH",
     ["rust", "rustfs", "mimalloc", "内存管理", "源码集成"]),
    ("rustfs-mimalloc-2-pitfalls.md", "2026-11-27-rustfs-mimalloc-pitfalls",
     "mimalloc V3 迁移避坑指南，五个暗雷逐个拆", "2026-11-27",
     "Axz7oK7Ps88dKtS7yaXR4ZLemFiIXePvJxOvjBk_-cuXJ_eSuQzYBJVJGNiDBUoB",
     ["rust", "rustfs", "mimalloc", "踩坑", "配置"]),
    ("rustfs-mimalloc-3-performance.md", "2026-11-27-rustfs-mimalloc-performance",
     "rustfs-mimalloc 性能工具箱，快速路径到内存归还", "2026-11-27",
     "Axz7oK7Ps88dKtS7yaXR4fOzLQIcifPFcRR4Rm6FGw4HKLPAfwoT4D8V_BvXtKP-",
     ["rust", "rustfs", "mimalloc", "性能分析", "API"]),
    ("rust-1-100-1-analysis.md", "2026-11-28-rust-1-100-1-analysis",
     "Rust 1.100.1 发布，一个补丁背后的类型推断事故", "2026-11-28",
     "Axz7oK7Ps88dKtS7yaXR4bcfiWV9cPESNskeAiHHCDcclUOouqa1WIKvO2UcBGpx",
     ["rust", "编译器", "类型推断", "版本解读"]),
    ("rustfs-fsync-fdatasync-guide.md", "2026-11-28-rustfs-fsync-guide",
     "RustFS 的 fsync 指南，五档取舍与组提交内幕", "2026-11-28",
     "Axz7oK7Ps88dKtS7yaXR4ROefzB1DXVQ7yS9uXr1O6WfsMNm3v-8t8P92pDLiTqG",
     ["rust", "rustfs", "fsync", "持久化", "源码分析"]),
    ("rust-fsync-fdatasync-best-practices.md", "2026-11-29-rust-fsync-best-practices",
     "write_all 成功数据却丢了，Rust 持久化避坑指南", "2026-11-29",
     "wS5nJk4dlcYQ2QZBv8V21szH0BjR58-lUmCk85KAKAHntdFDeX6shLUbwBvXtrTO",
     ["rust", "fsync", "持久化", "标准库", "跨平台"]),
    ("minio-vs-rustfs-fsync-comparison.md", "2026-11-29-minio-vs-rustfs-fsync",
     "MinIO 默认不刷目录，RustFS 凭什么说更安全", "2026-11-29",
     "wS5nJk4dlcYQ2QZBv8V21sE0oNburvYq-0Crwg2lF5LJs7GblZXiAPrXGk7KEcc5",
     ["rust", "minio", "rustfs", "fsync", "对象存储", "对照"]),
    ("rust-io-buffering-prealloc.md", "2026-12-01-rust-io-buffering-prealloc",
     "写 1 GiB 发了 1600 万次 write，Rust 缓冲该这么用", "2026-12-01",
     "wS5nJk4dlcYQ2QZBv8V21vbmyXxjUbfVBPQZ9M4YamqKJKBVAw4TRaDEPYU2xkQb",
     ["rust", "io", "缓冲", "预分配", "性能优化"]),
    ("rust-async-fsync-backpressure.md", "2026-12-01-rust-async-fsync-backpressure",
     "P99 从 20 毫秒涨到 4 秒，tokio 阻塞池的容量账", "2026-12-01",
     "wS5nJk4dlcYQ2QZBv8V21g6TLBEHkQ80RvrsDlPKibMt8VS1Knj9tXXje1dhdx4-",
     ["rust", "tokio", "异步", "背压", "fsync"]),
    ("rust-crash-consistency-template.md", "2026-12-01-rust-crash-consistency-template",
     "断电后配置变 0 字节，一份能抄的原子写模板", "2026-12-01",
     "wS5nJk4dlcYQ2QZBv8V21rQ1YwXAd9qEj0-DAmGSnfqDF6qX1ezQqBBZiX4JXKrU",
     ["rust", "原子写", "崩溃一致性", "错误处理"]),
    ("rust-fsync-series-checklist.md", "2026-12-01-rust-fsync-checklist",
     "fsync 系列收官，一份能贴工位的 Rust 持久化清单", "2026-12-01",
     "wS5nJk4dlcYQ2QZBv8V21ptmU9ZgoTnqIlCnfNtU0kiftkqOzJVAtX4O5WCDDVLW",
     ["rust", "fsync", "持久化", "检查清单", "排障"]),
]

EXT = {"rust": "rs", "rs": "rs", "bash": "sh", "sh": "sh", "shell": "sh",
       "text": "txt", "txt": "txt", "toml": "toml", "json": "json",
       "yaml": "yaml", "yml": "yaml", "python": "py", "py": "py", "sql": "sql"}
LANG_DISPLAY = {"rs": "rust", "sh": "bash", "txt": "text", "toml": "toml",
                "json": "json", "yaml": "yaml", "py": "python", "sql": "sql"}


def slug_from_code(code, section):
    pats = [
        r'\b(?:pub\s+)?(?:async\s+)?fn\s+([a-zA-Z_][a-zA-Z0-9_]*)',
        r'\b(?:pub\s+)?struct\s+([a-zA-Z_][a-zA-Z0-9_]*)',
        r'\b(?:pub\s+)?enum\s+([a-zA-Z_][a-zA-Z0-9_]*)',
        r'\b(?:pub\s+)?trait\s+([a-zA-Z_][a-zA-Z0-9_]*)',
        r'\b(?:pub\s+)?const\s+([A-Z][A-Z0-9_]*)',
        r'\b([A-Z][A-Z0-9_]{3,})\s*[=:]',
    ]
    for p in pats:
        m = re.search(p, code)
        if m:
            s = re.sub(r'[^a-z0-9]+', '-', m.group(1).lower()).strip('-')
            if 2 <= len(s) <= 40:
                return s
    if section:
        s = re.sub(r'[^a-zA-Z0-9]+', '-', section).strip('-').lower()
        s = re.sub(r'-+', '-', s)[:36].strip('-')
        if s:
            return s
    return 'snippet'


def extract_blocks(md):
    lines = md.split('\n')
    blocks, section = [], ''
    i = 0
    while i < len(lines):
        line = lines[i]
        m = re.match(r'^#{2,4}\s+(.*?)\s*$', line)
        if m:
            section = m.group(1)
        fm = re.match(r'^```([A-Za-z0-9_+-]*)\s*$', line)
        if fm:
            lang = fm.group(1).lower() or 'text'
            ext = EXT.get(lang, lang or 'txt')
            buf = []
            i += 1
            while i < len(lines) and not re.match(r'^```\s*$', lines[i]):
                buf.append(lines[i])
                i += 1
            code = '\n'.join(buf)
            blocks.append({"lang": lang, "ext": ext, "code": code,
                           "section": section, "name": slug_from_code(code, section)})
        i += 1
    return blocks


def yaml_str(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"') + '"'


os.makedirs(os.path.join(DST, "articles"), exist_ok=True)
index_rows = []
grand_total = 0

for src, slug, push_title, date, media_id, tags in ARTICLES:
    md = open(os.path.join(SRC, src), encoding='utf-8').read()
    inner_title = ''
    for line in md.split('\n'):
        if line.startswith('# '):
            inner_title = line[2:].strip()
            break
    blocks = extract_blocks(md)
    art_dir = os.path.join(DST, "articles", slug)
    snip_dir = os.path.join(art_dir, "snippets")
    os.makedirs(snip_dir, exist_ok=True)

    used, listing = set(), []
    for n, b in enumerate(blocks, 1):
        name = b['name']
        if name in used:
            name = f"{name}-{n}"
        used.add(name)
        fname = f"{n:02d}-{name}.{b['ext']}"
        with open(os.path.join(snip_dir, fname), 'w', encoding='utf-8') as f:
            f.write(b['code'].strip() + '\n')
        sec = b['section'] or '（无小节标题）'
        listing.append((fname, sec, len(b['code'].strip().split('\n'))))

    langs = sorted({LANG_DISPLAY.get(b['ext'], b['ext']) for b in blocks})
    fm = f"""---
title: {yaml_str(inner_title)}
account: Rust 实战学习
author: Rust 实战学习
url: ""
link_status: draft
draft_media_id: {media_id}
push_title: {yaml_str(push_title)}
published_at: {date}
collected_at: 2026-12-02
tags: [{', '.join(tags)}]
languages: [{', '.join(langs)}]
snippet_count: {len(blocks)}
code_status: as-is
license_note: 原文未声明许可；代码为公众号原创，收录仅作技术参考
---

# {inner_title}

> 出处：微信公众号「Rust 实战学习」，`{push_title}`。
> 状态：文章截至收录时仍在草稿箱，**尚无 mp.weixin.qq.com 正式链接**。
> 草稿 media_id：`{media_id}`。发布后请补齐 `url` 字段并把 `link_status` 改为 `published`。

## 代码块清单

| 文件 | 原文小节 | 行数 |
| --- | --- | --- |
"""
    for fname, sec, nlines in listing:
        fm += f"| `{fname}` | {sec} | {nlines} |\n"
    fm += f"""
共 {len(blocks)} 个代码块，按原文出现顺序编号，一段一文件，保持原样（未格式化、未改变量名、未删注释）。
"""
    with open(os.path.join(art_dir, "README.md"), 'w', encoding='utf-8') as f:
        f.write(fm)

    index_rows.append((date, slug, inner_title, langs, len(blocks)))
    grand_total += len(blocks)
    print(f"{slug}: {len(blocks)} 块")

# INDEX.md
idx = """# 收录总表

本仓库收录微信公众号技术文章里的代码块，按出处归档。当前条目全部来自公众号「Rust 实战学习」的原创技术文章，截至收录时仍在草稿箱，`url` 待发布后补齐（`link_status: draft`）。

| 发布日期 | 条目 | 标题 | 语言 | 代码块 |
| --- | --- | --- | --- | --- |
"""
for date, slug, title, langs, n in sorted(index_rows):
    idx += f"| {date} | [articles/{slug}](articles/{slug}/README.md) | {title} | {', '.join(langs)} | {n} |\n"
idx += f"\n合计 {len(index_rows)} 个条目，{grand_total} 个代码块。\n"
with open(os.path.join(DST, "INDEX.md"), 'w', encoding='utf-8') as f:
    f.write(idx)

print(f"\n条目数: {len(index_rows)}, 代码块总数: {grand_total}")
