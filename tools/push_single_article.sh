#!/bin/bash
# 来源：公众号「Rust 实战学习」文章配套工作流脚本
# 用途：单篇推送通用模板（含 token 获取、封面上传、草稿创建）
# 说明：本地绝对路径已脱敏为环境变量占位符，使用前按本机情况设置。

# 推送 Rust 1.100.1 解读文章到「Rust 实战学习」公众号草稿箱
set -u

WORKDIR="${WORKDIR}"

# 1. 精确加载默认组凭证
set -a
eval "$(grep -E '^WECHAT_(APPID|SECRET)=' ${HOME}/.wechat_mp.env)"
set +a

# 2. 获取 token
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

# 3. 上传封面
UPLOAD_RESP=$(curl -s -X POST \
    "https://api.weixin.qq.com/cgi-bin/material/add_material?access_token=${TOKEN}&type=image" \
    -F "media=@${WORKDIR}/cover-rust-1-100-1.png")
THUMB=$(echo "$UPLOAD_RESP" | jq -r '.media_id // empty')
if [ -z "$THUMB" ] || [ "$THUMB" = "null" ]; then
    echo "FATAL: 封面上传失败"
    echo "$UPLOAD_RESP" | jq '{errcode,errmsg}' 2>/dev/null || echo "$UPLOAD_RESP"
    exit 1
fi
echo "OK: 封面上传成功"

# 4. 构建草稿 JSON
CONTENT_HTML=$(cat "${WORKDIR}/rust-1-100-1-analysis.html")
TITLE="Rust 1.100.1 发布，一个补丁背后的类型推断事故"
DIGEST="1.100.0 两周后紧急发补丁，只为一个 Iterator 推断回归。全文翻译加开发者视角解读，讲清 unstable 改动为何影响 stable。"

DRAFT_JSON="/tmp/draft_rust_1101_$(date +%Y%m%d%H%M%S).json"
jq -n \
    --arg title "$TITLE" \
    --arg digest "$DIGEST" \
    --arg content "$CONTENT_HTML" \
    --arg thumb_media_id "$THUMB" \
    '{
        articles: [{
            title: $title,
            author: "Rust 实战学习",
            digest: $digest,
            content: $content,
            thumb_media_id: $thumb_media_id,
            need_open_comment: 1,
            only_fans_can_comment: 0
        }]
    }' > "$DRAFT_JSON"

# 5. 创建草稿
DRAFT_RESP=$(curl -s -X POST \
    "https://api.weixin.qq.com/cgi-bin/draft/add?access_token=${TOKEN}" \
    -H "Content-Type: application/json; charset=utf-8" \
    --data-binary "@${DRAFT_JSON}")
rm -f "$DRAFT_JSON"

MEDIA_ID=$(echo "$DRAFT_RESP" | jq -r '.media_id // empty')
if [ -z "$MEDIA_ID" ] || [ "$MEDIA_ID" = "null" ]; then
    echo "FATAL: 草稿创建失败"
    echo "$DRAFT_RESP" | jq '.' 2>/dev/null || echo "$DRAFT_RESP"
    exit 1
fi

echo ""
echo "========== 推送成功 =========="
echo "标题: $TITLE"
echo "摘要: $DIGEST"
echo "草稿 media_id: $MEDIA_ID"
echo "=============================="
