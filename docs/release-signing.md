# Windows 更新签名

0.3.54 及更早的已发布版本只检查 GitHub 摘要和 EXE 格式。从首个启用签名验证的客户端起，同一 Release 必须包含 RapooControl.exe 和 RapooControl.exe.minisig。缺少签名或验证失败会阻止更新。

1. 沿用已配置的发布密钥。仅首次配置时，由发布者本人在仓库外使用 Minisign 2.x 运行 `minisign -G -E`，交互设置口令。当前更新器使用 Ed25519，生成和签名时均需指定 `-E`。将私钥和备份留在仓库外，禁止写入日志或 CI。
2. 核对 `minisign.pub` 的第二行（Base64）与 `src-tauri/src/updater.rs` 中的 `UPDATE_PUBLIC_KEY` 一致后，运行 `npm.cmd run build:native -- --stage`。使用占位值的客户端无法自动更新，只能手动重装。禁止发布带 `--allow-placeholder-key` 的测试构建或直接分发 CI 产物。
3. 在 artifacts/release 下由发布者执行 `minisign -S -E -m RapooControl.exe`，若公钥保存在用户主目录，在 PowerShell 运行 `minisign -V -m RapooControl.exe -p "$HOME\minisign.pub"`。若使用非默认密钥位置，签名时指定 -s。
4. 将验证过的 EXE 及同名 .minisig 一起放入 GitHub Release 草稿，确认齐全后发布。任何重新构建都必须重新签名。换钥前需先使用旧密钥签发含新公钥的过渡版本。
