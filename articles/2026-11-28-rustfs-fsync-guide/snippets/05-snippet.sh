# 设置覆盖
curl -X PUT "http://<host>/rustfs/admin/v3/bucket-durability/<bucket>" \
     -d '{"mode":"file-sync"}'

# 读回，mode 为 null 表示继承全局
curl "http://<host>/rustfs/admin/v3/bucket-durability/<bucket>"

# 清除覆盖，恢复继承
curl -X DELETE "http://<host>/rustfs/admin/v3/bucket-durability/<bucket>"
