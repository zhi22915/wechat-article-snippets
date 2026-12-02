# 来源：公众号「Rust 实战学习」文章配套工作流脚本
# 用途：校验生成的 HTML 结构：标题/代码块/表格数量与残留标记
# 说明：本地绝对路径已脱敏为环境变量占位符，使用前按本机情况设置。

import re
h = open('rust-memory-backpressure-cn.html', encoding='utf-8').read()
print('总字符数:', len(h))
for tag in ['section', 'h2', 'h3', 'pre', 'table', 'ol', 'hr']:
    print(f'<{tag}>:', h.count(f'<{tag}'))
print('<p :', h.count('<p '))
print('残留 ** :', h.count('**'))
print('残留 ```:', h.count('```'))
# 检查所有 style 是否都有值
bad = re.findall(r"style=''", h)
print('空 style:', len(bad))
# 检查是否有 <style> 标签（微信会过滤）
print('<style> 标签:', h.count('<style'))
