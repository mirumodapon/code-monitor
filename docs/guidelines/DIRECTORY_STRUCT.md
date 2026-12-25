---
title: 目錄結構規範
description: 工作目錄的配置，以及 worktree 的建立與刪除。開始開發前與合併後閱讀。
updated: 2026-12-23
---

# 目錄結構規範

規定工作目錄與 worktree 的設置。分支、commit 與合併見 `GIT.md`。

---

## 1. 目錄配置

```
<工作目錄>/
├── main/                    # 主要 repo，永遠停在 main 分支
├── feat-user-login/         # worktree（做完就刪）
└── fix-order-total/         # worktree（做完就刪）
```

- `main/` **只用來合併**，不在裡面直接改程式碼
- 每個分支對應一個 **worktree**，所有改動都在 worktree 裡進行
- worktree 一律放在 `main/` 旁邊，不放在 `main/` 裡面
- worktree 目錄名稱 = 分支名稱把 `/` 換成 `-`

## 2. 建立

在 `main/` 裡執行，同時建立分支和 worktree。分支命名見 `GIT.md` 1.1。

```sh
git worktree add -b feat/user-login ../feat-user-login
```

## 3. 刪除

分支合併回 `main` 後**立刻**在 `main/` 裡刪除 worktree，再刪除分支。worktree 還在時，分支無法刪除。

```sh
git worktree remove ../feat-user-login
```

- 刪除失敗代表還有未提交的檔案，先確認內容，不直接用 `--force`
