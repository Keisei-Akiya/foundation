# 定期 pruning

インストーラーは毎日04:30に、配布済みの `foundation-prune.sh` を実行するcrontabを登録する。
時刻は実行マシンのローカル時間であり、タイムゾーンがAsia/Tokyoの環境では日本時間になる。
対象リポジトリは `~/.config/foundation/prune-repositories` に、絶対パスを1行ずつ記述する。
この設定は更新や再インストールで上書きしない。
既存の `~/bin/foundation-prune` に単純な絶対パスの `cd` が複数記述されている場合は、Gitリポジトリを重複なく初回設定へ移行する。
シェル展開などを含む曖昧な `cd` がある場合は警告を出し、設定と旧cronを残すため、内容を確認して `~/.config/foundation/prune-repositories` に絶対パスを手動で記述する。
旧cronに `~/infra/logs/foundation-prune.log` または `$HOME/infra/logs/foundation-prune.log` への標準出力・エラー追記がある場合は、新しいcronにも同じログ出力を引き継ぐ。
対象の追加・削除後は設定ファイルを編集する。

各リポジトリで `git fetch --prune origin` の後に `wt step prune --foreground` を実行する。
worktrunk既定の最小経過時間（1日）を使い、mise shimsを含むPATHを指定する。
存在しない対象や処理に失敗した対象は個別にスキップし、残りの対象も続ける。
旧スクリプトと crontab の無関係な行は変更しない。

`~/.config/foundation/prune-repositories` の記述例を次に示す。
1行が1つの対象リポジトリで、各行のリポジトリが掃除の対象になる。

```text
/home/user/repo/foundation
/home/user/other/project
```
