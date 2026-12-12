# Windows 更新签名

已发布的 0.3.54 及更早版本不检查 Minisign 签名。启用验签的客户端要求同一 Release 包含 `RapooControl.exe` 和 `RapooControl.exe.minisig`，缺少签名或验证失败都会阻止更新。

## 构建与签名

1. 核对 `%USERPROFILE%\rapoo.pub` 第二行与 `src-tauri/src/updater.rs` 中的 `UPDATE_PUBLIC_KEY` 一致。当前 Ed25519 公钥 ID 为 `936D9B20C4762E10`。
2. 在仓库根目录运行 `npm.cmd run build:native -- --stage`。禁止发布使用占位公钥的构建，它们无法自动更新。
3. 在 Windows CMD 中执行下列命令。Minisign 2.x 需要 `-E` 选择 Ed25519，省略 `-s` 会使用默认密钥。由发布者本人交互输入口令。

```bat
cd /d artifacts\release
minisign -S -E -s "%USERPROFILE%\.minisign\rapoo.key" -m RapooControl.exe
minisign -V -H -p "%USERPROFILE%\rapoo.pub" -m RapooControl.exe
```

4. 仅在验签通过后，将该 EXE 和同名 `.minisig` 一起上传到 GitHub Release 草稿，确认齐全后发布。重新构建后必须重新签名。

## 密钥管理

密钥只需生成一次。首次配置时由发布者本人在仓库外运行 `minisign -G -E -p "%USERPROFILE%\rapoo.pub" -s "%USERPROFILE%\.minisign\rapoo.key"`，交互设置口令。私钥和备份保存在仓库外，禁止写入日志或 CI。已有客户端依赖当前公钥时，换钥前需先用旧密钥签发含新公钥的过渡版本。
