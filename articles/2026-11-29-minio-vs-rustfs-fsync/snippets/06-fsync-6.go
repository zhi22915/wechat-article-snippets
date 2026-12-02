func renameAll(srcFilePath, dstFilePath, baseDir string) (err error) {
    if err = reliableRename(srcFilePath, dstFilePath, baseDir); err != nil {
        // ... 错误分类处理
    }
    return nil
}
