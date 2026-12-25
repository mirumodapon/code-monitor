---
title: Git 規範
description: 分支、commit 與合併的規則。開分支、commit 或合併前閱讀。
updated: 2026-12-23
git:
  username: claude
  email: claude@miru.cc
---

# Git 規範

規定分支、commit 與合併的做法。worktree 的設置見 `DIRECTORY_STRUCT.md` 第 1 節。

---

## 1. 工作流程

- `main` 分支**只接受合併**，不直接在上面 commit
- 每個功能、修正或文件改動，都開一個獨立的分支

### 1.1 分支命名

格式為 `<type>/<short-kebab-description>`，`type` 與 commit 的 type 相同（見 2.2），例如 `feat/user-login`、`fix/order-total`。

### 1.2 標準流程

1. 從最新的 `main` 開分支
2. 開發，並在適當的時間點 commit
3. 確認完整檢查通過（見 `implement.md` 第 2 節）
4. 用 `--no-ff` 合併回 `main`
5. 移除對應的 worktree 後刪除分支（見 `DIRECTORY_STRUCT.md` 1.3）

```sh
git merge --no-ff feat/user-login \
  -m "feat(auth): add user login" \
  -m "Merges branch 'feat/user-login'."

git branch -d feat/user-login
```

### 1.3 規則

- **一律使用 `--no-ff`**，讓歷史看得出每個功能的範圍
- 合併後**立刻**刪除分支
- 刪分支用 `-d`，不用 `-D`；`-d` 失敗代表還沒合併，或 worktree 還沒移除，要先查清楚原因
- 開分支之後 `main` 有新的 commit 時，先在分支上 rebase 到最新的 `main`，重新檢查後再合併
- 禁止對 `main` 強制推送
- 不使用 git hook，檢查由開發者手動執行

### 1.4 身分設定

- Author 為 {{ frontmatter.git.username }}，email 為 {{ frontmatter.git.email }}
- 只設定在 repo 層級，不修改全域的 git 設定

---

## 2. Commit

### 2.1 格式：Conventional Commits 1.0

```
<type>(<scope>): <subject>

<body>

<footer>
```

### 2.2 type

| type | 用途 |
|---|---|
| `feat` | 新功能 |
| `fix` | 修 bug |
| `refactor` | 不改變行為的重構 |
| `perf` | 效能改善 |
| `test` | 新增或修改測試（不動正式程式碼） |
| `docs` | 只改文件或註解 |
| `build` | 建置設定、依賴 |
| `ci` | CI 設定 |
| `style` | 只改格式 |
| `chore` | 其他雜事 |
| `revert` | 還原先前的 commit |

### 2.3 scope

- 使用受影響的套件或模組名稱
- 根目錄設定或跨多個套件的改動用 `repo`；依賴更新用 `deps`
- 只改文件時可以省略
- 一個 commit 動到兩個以上的套件，代表它可能該拆開；真的無法拆才用 `repo`

### 2.4 subject

- 英文祈使句、小寫開頭、不加句號：`add`，不是 `added` 或 `adds`
- 50 個字元以內，最多 72

### 2.5 body

- 與 subject 之間空一行，每行 72 字元換行
- 寫**為什麼**要改，以及 diff 看不出來的取捨；不逐行描述 diff 的內容
- 一眼就看得懂的小改動可以省略

### 2.6 footer

- 破壞相容性的改動：寫 `BREAKING CHANGE: <說明>`，並在 type 或 scope 後面加 `!`
- 對應 ADR：`Refs: ADR-0002`
- 如果沒有則不寫
- **禁止**引用 spec 章節
- **禁止** `Co-Authored-By` 等署名 trailer

### 2.7 原子性

- 一個 commit 只做一件事；重構和行為改動分開
- **每個 commit 都必須通過完整檢查**，以後才能用 `git bisect` 找問題
- 適當的時間點：一個能獨立說明的步驟完成，而且測試通過的時候

### 2.8 合併 commit

- 一樣遵守 Conventional Commits
- subject 是**整個分支的總結**，type 和 scope 取分支的主要內容
- body 第一行寫 `Merges branch '<branch>'.`，接著可以條列重點

### 2.9 範例

```
fix(order): keep the total in sync when an item is removed

The total was only recalculated on insert, so removing an item left
a stale amount that was later charged to the customer.

Derive the total from the items instead of storing it separately.
```

---

## 3. 機密

- 禁止 commit 任何密碼、token、金鑰或實際的環境設定檔，只提交範本
- commit 前檢查暫存的內容，CI 再執行機密掃描
- 不小心 commit 了機密時，**立刻撤銷該機密**，再處理 git 歷史

---

## 4. 合併檢查清單

合併前：

- [ ] 分支名稱符合 1.1
- [ ] 所有 commit 符合第 2 節，沒有 `Co-Authored-By`
- [ ] 沒有提交機密
- [ ] 符合 `implement.md` 的完成的定義

合併時與合併後：

- [ ] 使用 `--no-ff`，合併訊息符合 2.8
- [ ] 分支已刪除
