#!/usr/bin/env python3
# 来源：公众号「Rust 实战学习」文章配套工作流脚本
# 用途：Markdown 转微信内联样式 HTML（样式全内联，微信会过滤 <style>）
# 说明：本地绝对路径已脱敏为环境变量占位符，使用前按本机情况设置。

"""把本项目的中文稿 Markdown 转成微信公众号可用的内联样式 HTML。"""
import html
import re
import sys

SRC = sys.argv[1] if len(sys.argv) > 1 else "rust-memory-backpressure-cn.md"
DST = sys.argv[2] if len(sys.argv) > 2 else "rust-memory-backpressure-cn.html"

P = "font-size:16px;line-height:1.85;color:#333;margin:18px 0;"
H2 = ("font-size:20px;font-weight:bold;color:#1a1a1a;margin:36px 0 18px;"
      "padding-left:12px;border-left:4px solid #09B83E;line-height:1.5;")
H3 = "font-size:18px;font-weight:bold;color:#1a1a1a;margin:28px 0 14px;line-height:1.5;"
CODE_BLOCK = ("display:block;background:#f6f8fa;border:1px solid #e6e8eb;border-radius:6px;"
              "padding:14px 16px;margin:18px 0;overflow-x:auto;font-size:13px;"
              "line-height:1.6;color:#24292f;font-family:Menlo,Consolas,monospace;white-space:pre;")
INLINE_CODE = ("background:#f2f4f6;padding:2px 6px;border-radius:4px;font-size:14px;"
               "color:#c7254e;font-family:Menlo,Consolas,monospace;")
LI = "font-size:16px;line-height:1.85;color:#333;margin:8px 0;"
HR = "border:none;border-top:1px solid #e6e8eb;margin:36px 0;"
TABLE = ("border-collapse:collapse;width:100%;margin:20px 0;font-size:14px;")
TH = ("border:1px solid #e6e8eb;padding:10px;background:#f6f8fa;font-weight:bold;"
      "text-align:left;color:#1a1a1a;")
TD = "border:1px solid #e6e8eb;padding:10px;color:#333;"
NOTE = ("font-size:13px;color:#888;background:#fafafa;border-left:3px solid #ccc;"
        "padding:12px 14px;margin:24px 0;line-height:1.7;")


def inline(text):
    """处理行内代码与加粗，先转义 HTML。"""
    text = html.escape(text, quote=False)
    text = re.sub(r"\*\*(.+?)\*\*", r"<strong style='font-weight:bold;'>\1</strong>", text)
    text = re.sub(r"`([^`]+)`", lambda m: f"<code style='{INLINE_CODE}'>{m.group(1)}</code>", text)
    return text


def convert(md):
    lines = md.split("\n")
    out = []
    # 丢弃第一个 H1（标题在公众号里单独设置）
    if lines and lines[0].startswith("# "):
        lines = lines[1:]
    i = 0
    n = len(lines)
    while i < n:
        line = lines[i]

        if not line.strip():
            i += 1
            continue

        # 代码块
        if line.startswith("```"):
            i += 1
            buf = []
            while i < n and not lines[i].startswith("```"):
                buf.append(lines[i])
                i += 1
            i += 1  # 跳过结束 ```
            out.append(f"<pre style='{CODE_BLOCK}'><code>{html.escape(chr(10).join(buf), quote=False)}</code></pre>")
            continue

        # 分隔线
        if line.strip() == "---":
            out.append(f"<hr style='{HR}'>")
            i += 1
            continue

        # 标题
        m = re.match(r"^(#{2,3})\s+(.*)$", line)
        if m:
            level = len(m.group(1))
            style = H2 if level == 2 else H3
            out.append(f"<h{level} style='{style}'>{inline(m.group(2))}</h{level}>")
            i += 1
            continue

        # 表格
        if line.startswith("|") and i + 1 < n and re.match(r"^\|[\s:|-]+\|$", lines[i + 1].strip()):
            header = [c.strip() for c in line.strip().strip("|").split("|")]
            i += 2
            rows = []
            while i < n and lines[i].startswith("|"):
                rows.append([c.strip() for c in lines[i].strip().strip("|").split("|")])
                i += 1
            t = [f"<table style='{TABLE}'>"]
            t.append("<thead><tr>" + "".join(f"<th style='{TH}'>{inline(c)}</th>" for c in header) + "</tr></thead>")
            t.append("<tbody>")
            for r in rows:
                t.append("<tr>" + "".join(f"<td style='{TD}'>{inline(c)}</td>" for c in r) + "</tr>")
            t.append("</tbody></table>")
            out.append("".join(t))
            continue

        # 有序列表
        m = re.match(r"^(\d+)\.\s+(.*)$", line)
        if m:
            items = []
            while i < n:
                mm = re.match(r"^(\d+)\.\s+(.*)$", lines[i])
                if not mm:
                    break
                items.append(mm.group(2))
                i += 1
            out.append("<ol style='margin:18px 0;padding-left:24px;'>"
                       + "".join(f"<li style='{LI}'>{inline(x)}</li>" for x in items) + "</ol>")
            continue

        # 普通段落（合并连续非空、非特殊行）
        buf = [line]
        i += 1
        while i < n:
            nxt = lines[i]
            if (not nxt.strip() or nxt.startswith("#") or nxt.startswith("```")
                    or nxt.startswith("|") or nxt.strip() == "---" or re.match(r"^\d+\.\s", nxt)):
                break
            buf.append(nxt)
            i += 1
        para = " ".join(x.strip() for x in buf)
        style = NOTE if para.startswith("原文作者") else P
        out.append(f"<p style='{style}'>{inline(para)}</p>")

    return "\n".join(out)


body = convert(open(SRC, encoding="utf-8").read())
full = ("<section style='font-family:-apple-system,BlinkMacSystemFont,\"PingFang SC\","
        "\"Helvetica Neue\",sans-serif;padding:8px 4px;'>"
        + body + "</section>")
open(DST, "w", encoding="utf-8").write(full)
print(f"HTML 已生成: {DST} ({len(full)} 字符)")
