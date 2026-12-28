# Windows 测试与构建说明

- `windows-test.yml`：只在提交 Pull Request 时自动运行，仅测试 Windows amd64，并复用同一份 Cargo 缓存。
- `build.yml`：只能在 Actions 页面手动触发，填写 tag（可填写标题）；只构建 Windows amd64 单文件 exe，并发布到 Releases。
- 发布前如果已经有同名 Release 或 tag，会先删除旧的 Release 和 tag，再重新发布。
- 更新报告放在 `更新报告/<tag>.md`，发布时会自动作为 Release 说明。
