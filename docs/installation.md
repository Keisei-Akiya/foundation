# インストールと更新時のHermes TUI設定

foundationのインストールと更新では、Hermesの `display.interface` を `tui` に設定するか確認する。
Enterまたは `y` を選ぶと設定し、`n` を選ぶと変更しない。
この回答は保存しない。
TUI widgetを使うには、HermesのTUI interfaceが必要である。

対話端末が使えない場合は設定を変更せず、手動設定コマンドを表示する。
表示されたコマンドを実行すると、Hermesの `display.interface` を `tui` に設定できる。
`foundation update --check` は設定を変更せず、この確認も行わない。

インストールと更新では、Hermesの設定操作に失敗した場合はエラーで終了する。
インストールでは、インストール自体が完了した後のTUI設定に失敗したことを報告する。
更新でも、TUI設定の読み書きやHermes CLI実行に失敗した場合は更新処理のエラーとして扱う。
