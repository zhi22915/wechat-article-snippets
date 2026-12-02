#!/bin/bash
# 来源：公众号「Rust 实战学习」文章配套工作流脚本
# 用途：批量推送三篇系列（一次 token，循环传封面建草稿）
# 说明：本地绝对路径已脱敏为环境变量占位符，使用前按本机情况设置。

# 批量推送 rustfs-mimalloc 系列三篇文章到「Rust 实战学习」公众号草稿箱
set -u

WORKDIR="${WORKDIR}"

# 1. 精确加载默认组凭证
set -a
eval "$(grep -E '^WECHAT_(APPID|SECRET)=' ${HOME}/.wechat_mp.env)"
set +a

# 2. 获取 token（一次获取，2 小时内有效）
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
echo ""

push_one() {
    local html_file="$1"
    local cover_file="$2"
    local title="$3"
    local digest="$4"

    echo ">>> 开始推送: $title"

    # 上传封面
    local UPLOAD_RESP=$(curl -s -X POST \
        "https://api.weixin.qq.com/cgi-bin/material/add_material?access_token=${TOKEN}&type=image" \
        -F "media=@${WORKDIR}/${cover_file}")
    local THUMB=$(echo "$UPLOAD_RESP" | jq -r '.media_id // empty')
    if [ -z "$THUMB" ] || [ "$THUMB" = "null" ]; then
        echo "  FATAL: 封面上传失败"
        echo "$UPLOAD_RESP" | jq '{errcode,errmsg}' 2>/dev/null || echo "$UPLOAD_RESP"
        return 1
    fi
    echo "  封面上传 OK"

    # 构建草稿 JSON
    local CONTENT_HTML=$(cat "${WORKDIR}/${html_file}")
    local DRAFT_JSON="/tmp/draft_$(date +%Y%m%d%H%M%S)_$$.json"
    jq -n \
        --arg title "$title" \
        --arg author "Rust 实战学习" \
        --arg digest "$digest" \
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

    # 创建草稿
    local DRAFT_RESP=$(curl -s -X POST \
        "https://api.weixin.qq.com/cgi-bin/draft/add?access_token=${TOKEN}" \
        -H "Content-Type: application/json; charset=utf-8" \
        --data-binary "@${DRAFT_JSON}")
    rm -f "$DRAFT_JSON"

    local MEDIA_ID=$(echo "$DRAFT_RESP" | jq -r '.media_id // empty')
    if [ -z "$MEDIA_ID" ] || [ "$MEDIA_ID" = "null" ]; then
        echo "  FATAL: 草稿创建失败"
        echo "$DRAFT_RESP" | jq '.' 2>/dev/null || echo "$DRAFT_RESP"
        return 1
    fi
    echo "  草稿创建 OK: media_id=$MEDIA_ID"
    echo "$MEDIA_ID" >> /tmp/series_media_ids_$$
}

# 推送三篇
push_one "rustfs-mimalloc-1-integration.html" "cover-mimalloc-1-integration.png" \
    "RustFS 把 mimalloc 装进对象存储的四个关键设计" \
    "拆解 RustFS 如何用 rustfs-mimalloc 替换全局分配器：四套 cfg 分支、包装层、Linux no_thp 与 purge_delay=0，源码级实战。"

push_one "rustfs-mimalloc-2-pitfalls.html" "cover-mimalloc-2-pitfalls.png" \
    "mimalloc V3 迁移避坑指南，五个暗雷逐个拆" \
    "option_set 与 option_set_default 的区别、THP 大页、override 平台差异、size 契约与地址查询陷阱，五个暗雷逐个拆解。"

push_one "rustfs-mimalloc-3-performance.html" "cover-mimalloc-3-performance.png" \
    "rustfs-mimalloc 性能工具箱，快速路径到内存归还" \
    "stats 统计、purge 内存归还、小对象快速路径、专用堆与 ThreadHeap、no_profile 开关，系统梳理 V3 性能工具箱。"

echo ""
echo "========== 系列推送完成 =========="
cat /tmp/series_media_ids_$$ 2>/dev/null | nl -ba
rm -f /tmp/series_media_ids_$$
