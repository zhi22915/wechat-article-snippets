// 概念示例，稳定版暂不支持
const fn first<I: ~const Iterator>(mut iter: I) -> Option<I::Item> {
    iter.next()
}
