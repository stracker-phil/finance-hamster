# Sourced by scripts that start or stop Hamster. `app_pids path/to/hamster` lists the app process ids of
# the release or the debug build, whichever the path names, wherever it runs from: a process started by the
# bundle's binary path, with any flags or arguments (a first `show`, `focus` or `open <url>` becomes the app),
# except the CLI client subcommands in `clients`, which ask the running app and never become it.
app_pids() {
  local bundle='Hamster'
  [[ "$1" == *"Hamster (Debug).app/"* ]] && bundle='Hamster \(Debug\)'
  local clients='status|hide|quit|run|commands|link|profile|dev'
  pgrep -lf "^/.*/${bundle}\.app/Contents/MacOS/hamster( |$)" \
    | grep -vE "/hamster( -[^ ]+)* (${clients})( |$)" | cut -d' ' -f1 | grep .
}
