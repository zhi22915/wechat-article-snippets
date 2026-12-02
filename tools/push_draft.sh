#!/bin/bash
# 来源：公众号「Rust 实战学习」文章配套工作流脚本
# 用途：单篇推送草稿箱（内联微信 API，凭证从 ~/.wechat_mp.env 默认组提取）
# 说明：本地绝对路径已脱敏为环境变量占位符，使用前按本机情况设置。

# 推送文章到「Rust 实战学习」公众号草稿箱（使用默认组凭证）
# 直接内联微信 API 调用，避免 CRLF 换行符的辅助脚本 source 问题
set -u

WORKDIR="${WORKDIR}"

# 1. 精确加载默认组凭证（跳过文件里的裸中文注释行）
set -a
eval "$(grep -E '^WECHAT_(APPID|SECRET)=' ${HOME}/.wechat_mp.env)"
set +a

# 2. 获取 token（用 --data-urlencode 保证凭证中的特殊字符安全）
TOKEN_RESP=$(curl -s -G "https://api.weixin.qq.com/cgi-bin/token" \
    --data-urlencode "grant_type=client_credential" \
    --data-urlencode "appid=${WECHAT_APPID}" \
    --data-urlencode "secret=${WECHAT_SECRET}")
TOKEN=$(echo "$TOKEN_RESP" | jq -r '.access_token // empty')
if [ -z "$TOKEN" ] || [ "$TOKEN" = "null" ]; then
    echo "FATAL: access_token 获取失败"
    echo "$TOKEN_RESP" | jq '{errcode,errmsg}' 2>/dev/null || echo "$TOKEN_RESP"
    exit 1
fi
echo "OK: access_token 获取成功"

# 3. 上传封面图到永久素材库
COVER="$WORKDIR/cover-memory-backpressure.png"
UPLOAD_RESP=$(curl -s -X POST \
    "https://api.weixin.qq.com/cgi-bin/material/add_material?access_token=${TOKEN}&type=image" \
    -F "media=@${COVER}")
THUMB_MEDIA_ID=$(echo "$UPLOAD_RESP" | jq -r '.media_id // empty')
if [ -z "$THUMB_MEDIA_ID" ] || [ "$THUMB_MEDIA_ID" = "null" ]; then
    echo "FATAL: 封面上传失败"
    echo "$UPLOAD_RESP" | jq '{errcode,errmsg}' 2>/dev/null || echo "$UPLOAD_RESP"
    exit 1
fi
echo "OK: 封面上传成功, thumb_media_id 已获取"

# 4. 读取 HTML 正文，构建草稿 JSON
CONTENT_HTML=$(cat "$WORKDIR/rust-memory-backpressure-cn.html")
TITLE="90% 的 Rust 内存问题，都栽在这两个隐藏陷阱上"
AUTHOR="Rust 实战学习"
DIGEST="Rust 服务如何躲过 OOM killer？三种内存限界方案与两个隐藏陷阱，从 cgroup 到 jemalloc 完整拆解。"

DRAFT_JSON="/tmp/draft_rust_backpressure_$(date +%Y%m%d%H%M%S).json"
jq -n \
    --arg title "$TITLE" \
    --arg author "$AUTHOR" \
    --arg digest "$DIGEST" \
    --arg content "$CONTENT_HTML" \
    --arg thumb_media_id "$THUMB_MEDIA_ID" \
    '{
        articles: [{
            title: $title,
            author: $author,
            digest: $digest,
            content: $content,
            thumb_media_id: $thumb_media_id,
            need_open_comment: 1,
            only_fans_can_comment: 0
        }]
    }' > "$DRAFT_JSON"
echo "OK: 草稿 JSON 已构建 ($(wc -c < "$DRAFT_JSON") 字节)"

# 5. 创建草稿
DRAFT_RESP=$(curl -s -X POST \
    "https://api.weixin.qq.com/cgi-bin/draft/add?access_token=${TOKEN}" \
    -H "Content-Type: application/json; charset=utf-8" \
    --data-binary "@${DRAFT_JSON}")
rm -f "$DRAFT_JSON"

DRAFT_MEDIA_ID=$(echo "$DRAFT_RESP" | jq -r '.media_id // empty')
if [ -z "$DRAFT_MEDIA_ID" ] || [ "$DRAFT_MEDIA_ID" = "null" ]; then
    echo "FATAL: 草稿创建失败"
    echo "$DRAFT_RESP" | jq '.' 2>/dev/null || echo "$DRAFT_RESP"
    exit 1
fi

echo ""
echo "========== 推送成功 =========="
echo "标题: $TITLE"
echo "作者: $AUTHOR"
echo "摘要: $DIGEST"
echo "草稿 media_id: $DRAFT_MEDIA_ID"
echo "=============================="
