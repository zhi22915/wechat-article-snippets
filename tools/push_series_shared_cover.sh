#!/bin/bash
# 来源：公众号「Rust 实战学习」文章配套工作流脚本
# 用途：批量推送四篇系列（封面复用同一 thumb_media_id）
# 说明：本地绝对路径已脱敏为环境变量占位符，使用前按本机情况设置。

# 推送「Rust 文件 IO 最佳实践」四篇系列到「Rust 实战学习」草稿箱
# 封面使用默认图片（裁剪后的 900x383 湖景图），四篇复用同一 thumb_media_id
set -u

WORKDIR="${WORKDIR}"
COVER="${WORKDIR}/cover-default-2351.jpg"

# 1. 精确加载默认组凭证（文件含裸中文注释，不能整体 source）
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

# 3. 上传默认封面（仅一次）
UPLOAD_RESP=$(curl -s -X POST \
    "https://api.weixin.qq.com/cgi-bin/material/add_material?access_token=${TOKEN}&type=image" \
    -F "media=@${COVER}")
THUMB=$(echo "$UPLOAD_RESP" | jq -r '.media_id // empty')
if [ -z "$THUMB" ] || [ "$THUMB" = "null" ]; then
    echo "FATAL: 封面上传失败"
    echo "$UPLOAD_RESP" | jq '{errcode,errmsg}' 2>/dev/null || echo "$UPLOAD_RESP"
    exit 1
fi
echo "OK: 默认封面上传成功, thumb_media_id=${THUMB}"

# 4. 四篇内容定义
TITLES=(
  "写 1 GiB 发了 1600 万次 write，Rust 缓冲该这么用"
  "P99 从 20 毫秒涨到 4 秒，tokio 阻塞池的容量账"
  "断电后配置变 0 字节，一份能抄的原子写模板"
  "fsync 系列收官，一份能贴工位的 Rust 持久化清单"
)
DIGESTS=(
  "从标准库源码拆起：File 不带缓冲、BufWriter 的 Drop 吞错误、set_len 只改长度不分配块，再落到预分配、页缓存与 O_DIRECT 的取舍。"
  "tokio::fs 的每次操作都在阻塞池，默认 512 线程也有打满的时候。讲清 complete_inflight 的顺序保证，给出 Semaphore、字节预算、写队列三层背压。"
  "一份能直接抄进项目的原子写模板：写数据、sync_data、rename、sync_all 目录四步提交，配 ErrorKind 分类、残留清理与故障注入测试。"
  "把七篇源码剖析压成三层模型、三平台语义速查、五档 durability 对照、四套场景清单与一棵排障决策树。"
)
HTMLS=(
  "rust-io-buffering-prealloc.html"
  "rust-async-fsync-backpressure.html"
  "rust-crash-consistency-template.html"
  "rust-fsync-series-checklist.html"
)

# 5. 逐篇创建草稿
echo ""
echo "========== 开始创建四篇草稿 =========="
for i in 0 1 2 3; do
    DRAFT_JSON="/tmp/draft_bp_${i}_$(date +%Y%m%d%H%M%S).json"
    jq -n \
        --arg title "${TITLES[$i]}" \
        --arg digest "${DIGESTS[$i]}" \
        --arg content "$(cat "${WORKDIR}/${HTMLS[$i]}")" \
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

    DRAFT_RESP=$(curl -s -X POST \
        "https://api.weixin.qq.com/cgi-bin/draft/add?access_token=${TOKEN}" \
        -H "Content-Type: application/json; charset=utf-8" \
        --data-binary "@${DRAFT_JSON}")
    rm -f "$DRAFT_JSON"

    MEDIA_ID=$(echo "$DRAFT_RESP" | jq -r '.media_id // empty')
    if [ -z "$MEDIA_ID" ] || [ "$MEDIA_ID" = "null" ]; then
        echo "FAIL 第 $((i+1)) 篇: ${TITLES[$i]}"
        echo "$DRAFT_RESP" | jq '{errcode,errmsg}' 2>/dev/null || echo "$DRAFT_RESP"
    else
        echo "OK 第 $((i+1)) 篇: ${TITLES[$i]}"
        echo "   media_id: ${MEDIA_ID}"
    fi
done
echo "======================================"
