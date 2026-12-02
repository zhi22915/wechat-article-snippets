// MINIO_FS_OSYNC，默认 off
globalFSOSync, err = config.ParseBool(env.Get(config.EnvFSOSync, config.EnableOff))
