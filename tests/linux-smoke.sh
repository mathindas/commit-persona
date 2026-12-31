#!/usr/bin/env bash
# Exercise the packaged Tauri app on an isolated Xvfb display with synthetic Git data.
set -euo pipefail
app=$(realpath "$1")
[[ -x "$app" && "$app" =~ ^/[a-zA-Z0-9_./-]+$ ]]
if [[ ${COMMIT_PERSONA_XVFB:-0} != 1 ]]; then
  exec xvfb-run -a -s '-screen 0 1280x900x24 -nolisten tcp' dbus-run-session -- env COMMIT_PERSONA_XVFB=1 bash "$0" "$@"
fi
[[ -n "$DISPLAY" ]]
work=$(mktemp -d /tmp/commit-persona-smoke.XXXXXXXXXX)
export HOME="$work/sample/source" XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data"
export XDG_CACHE_HOME="$work/cache" GIT_CONFIG_NOSYSTEM=1 GCM_CREDENTIAL_STORE=none
export TAURI_WEBVIEW_AUTOMATION=true WEBKIT_DISABLE_DMABUF_RENDERER=1
export LIBGL_ALWAYS_SOFTWARE=1 GDK_BACKEND=x11 GSETTINGS_BACKEND=memory NO_AT_BRIDGE=1
export LANG=C.UTF-8 LC_ALL=C.UTF-8 NO_PROXY=127.0.0.1 no_proxy=127.0.0.1
unset GIT_DIR GIT_WORK_TREE GIT_CONFIG_GLOBAL GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL
unset GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL EMAIL
mkdir -p "$HOME" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
cd "$work"
printf '[user]\n name = Inherited Example\n email = inherited@example.test\n' > "$HOME/.gitconfig"
git init -qb main sample
test -d sample/source
git -C sample remote add origin https://git.example.test:8443/one/two/sample.git
git init -qb main other

# Cold-start a separate library for the full workload. The app inspects real Git roots.
if [[ ${2:-} == --load ]]; then
  library="$XDG_DATA_HOME/app.gitidentity.manager"
  mkdir -p "$library"
  {
    printf '{"version":1,"nextId":102,"profiles":[{"id":101,"label":"Work","name":"Taylor Example","email":"taylor@example.test","preference":null}],"repos":['
    for ((i=1; i<=100; i++)); do
      path="$work/project-$i"
      if (( i <= 80 )); then
        cp -a sample "$path"
      elif (( i <= 90 )); then
        mkdir "$path"
      fi
      if (( i > 1 )); then printf ','; fi
      printf '{"id":%d,"path":"%s","profileId":null,"remote":null,"push":false}' "$i" "$path"
    done
    printf ']}\n'
  } > "$library/library.json"
fi

base=http://127.0.0.1:4455
session=''
WebKitWebDriver --port=4455 &
driver=$!
cleanup() {
  if [[ -n "$session" ]]; then
    curl -sS --max-time 5 -X DELETE "$base/session/$session" >/dev/null || true
  fi
  kill "$driver" 2>/dev/null || true
  cd /
  if [[ "$work" == /tmp/commit-persona-smoke.?????????? ]]; then rm -rf -- "$work"; fi
}
trap cleanup EXIT
for i in {1..50}; do
  kill -0 "$driver"
  curl -fs --max-time 2 "$base/status" >/dev/null && break
  sleep .2
done
post() {
  curl -sS --max-time 90 -H 'Content-Type: application/json' -d "$2" "$base/$1"
}
result=$(post session "{\"capabilities\":{\"alwaysMatch\":{\"webkitgtk:browserOptions\":{\"binary\":\"$app\",\"args\":[]}}}}")
session=$(printf '%s' "$result" | sed -n 's/.*"sessionId" *: *"\([a-zA-Z0-9-]*\)".*/\1/p')
if [[ -z "$session" ]]; then printf '%s\n' "$result"; exit 1; fi
echo 'WebKit session started'

# All scripts are fixed test strings. No Git or user-supplied content is interpolated.
js() {
  post "session/$session/execute/sync" "{\"script\":\"$1\",\"args\":[]}"
}
wait_for() {
  for i in {1..60}; do
    result=$(js "return Boolean($1)")
    [[ "$result" =~ \"value\":[[:space:]]*true ]] && return
    sleep .25
  done
  echo "Timed out waiting for $1"
  js "return [document.title,document.querySelectorAll('article.repo').length,document.querySelector('.summary')?.innerText,window.searchProgress]"
  exit 1
}
click() {
  local button="Array.from(document.querySelectorAll('button')).find(b => (b.textContent.trim() === '$1' || b.getAttribute('aria-label') === '$1') && !b.disabled)"
  wait_for "$button"
  js "($button).click()" >/dev/null
}
wait_for "document.title === 'Commit Persona' && document.querySelector('.brand')?.textContent.trim() === 'Commit Persona'"
if [[ ${2:-} == --load ]]; then
  wait_for "document.querySelector('.summary')?.innerText.includes('Last refreshed')"
  wait_for "document.querySelectorAll('article.repo').length === 100"
  echo '100-entry cold start passed'
  git -C project-37 config --local user.name 'Terminal Example'
  # Observe the progress text in the WebView so WebDriver round trips cannot miss a fast refresh.
  observe="const summary = document.querySelector('.summary');
    const input = document.querySelector('input[type=search]');
    const observer = new MutationObserver(() => {
      const current = summary.innerText;
      if (!/Inspecting [1-9][0-9]? of 100/.test(current)) return;
      if (!input.value) {
        input.value = 'project-37';
        input.dispatchEvent(new Event('input',{bubbles:true}));
      } else if (document.querySelectorAll('article.repo').length === 1 &&
                 document.querySelector('article.repo .folder-name strong').textContent.trim() === input.value) {
        window.searchProgress = current;
        observer.disconnect();
      }
    });
    observer.observe(summary,{subtree:true,characterData:true,childList:true});"
  js "${observe//$'\n'/ }" >/dev/null
  click 'Refresh All'
  wait_for "window.searchProgress"
  js 'return window.searchProgress'
  echo
  js "document.querySelector('.repo .folder-name').click()" >/dev/null
  wait_for "document.querySelector('.summary').innerText.includes('Last refreshed') && document.body.innerText.includes('Terminal Example')"
  echo 'Search, incremental results and external edit checks passed'
  js "const input = document.querySelector('input[type=search]'); input.value = ''; input.dispatchEvent(new Event('input',{bubbles:true}));" >/dev/null
  wait_for "document.querySelectorAll('article.repo .account-trigger:enabled').length === 80 && document.querySelectorAll('article .error').length === 20"
  wait_for "Array.from(document.querySelectorAll('article .error')).filter(e => e.innerText.includes('Folder missing')).length === 10"
  wait_for "Array.from(document.querySelectorAll('article .error')).filter(e => e.innerText.includes('No supported Git')).length === 10"
  js "document.querySelector('.tools button:last-child').click()" >/dev/null
  wait_for "document.body.innerText.includes('concurrent workers')"
  js "return document.body.innerText.split(String.fromCharCode(10)).find(s=>s.includes('concurrent workers'))"
  echo
  echo 'Desktop refresh reported 80 healthy and 20 failed entries'
  exit 0
fi

wait_for "document.body.innerText.includes('Global Git') && document.body.innerText.includes('inherited@example.test')"
click 'Use account'
wait_for "document.querySelector('dialog[open] form input')"
js "const fields = document.querySelectorAll('dialog form input'); ['Personal','taylor','Taylor Example','taylor@example.test'].forEach((value,i) => { fields[i].value = value; fields[i].dispatchEvent(new Event('input', {bubbles:true})); });" >/dev/null
click 'Save account'
wait_for "document.body.innerText.includes('Account saved')"
echo 'Account creation passed'
click 'Add folder'
picker=''
for i in {1..25}; do
  sleep .5
  tree=$(xwininfo -root -tree)
  picker=$(sed -n '/"Add Git folders"/s/^[ ]*\(0x[0-9a-fA-F]*\).*/\1/p' <<<"$tree" | head -1)
  [[ -n "$picker" ]] && break
done
if [[ -z "$picker" ]]; then
  js 'return document.title'
  exit 1
fi
echo "Picker opened $picker"
for i in {1..40}; do
  if xwininfo -id "$picker" | grep -q IsViewable; then break; fi
  sleep .25
done
sleep 2
timeout 10 xdotool windowfocus --sync "$picker"
# The isolated HOME is the empty source subfolder. Alt+Home selects it.
xdotool key --clearmodifiers alt+Home
sleep 2
xdotool key Return
sleep 2
if xwininfo -id "$picker" 2>/dev/null | grep -q 'IsViewable'; then
  xdotool windowfocus "$picker" key alt+o
  sleep 2
fi
if xwininfo -id "$picker" 2>/dev/null | grep -q 'IsViewable'; then
  xdotool windowfocus "$picker" key alt+s
  sleep 2
fi
if xwininfo -id "$picker" 2>/dev/null | grep -q 'IsViewable'; then
  echo 'Picker still visible'
  exit 1
fi
echo 'GTK picker accepted selection'
wait_for "document.querySelector('article.repo .account-trigger:enabled')"
js "document.querySelector('.repo .folder-name').click()" >/dev/null
wait_for "document.body.innerText.includes('Inherited Example') && document.body.innerText.includes('git.example.test:8443')"
js "document.querySelector('article.repo .account-trigger').click()" >/dev/null
wait_for "document.querySelector('.option-list .option')"
js "document.querySelector('.option-list .option').click()" >/dev/null
echo 'Native picker and Git inspection passed'
wait_for "document.querySelector('dialog[open]')?.innerText.includes('Assign account')"
click 'Preview changes'
wait_for "document.querySelector('dialog').innerText.includes('taylor@example.test')"
test "$(git -C sample config user.name)" = 'Inherited Example'
click 'Apply'
wait_for "document.body.innerText.includes('Changes verified')"
click 'Done'
wait_for "document.body.innerText.includes('Matches account')"
test "$(git -C sample config --local user.name)" = 'Taylor Example'
test "$(git -C sample config --local user.email)" = 'taylor@example.test'
test "$(git -C sample remote get-url origin)" = 'https://git.example.test:8443/one/two/sample.git'
test "$(git -C other config user.name)" = 'Inherited Example'
git -C sample config --local user.name 'Terminal Example'
click 'Refresh All'
wait_for "document.body.innerText.includes('Drift detected') && document.body.innerText.includes('Terminal Example')"
echo 'Preview, Apply, repository isolation and Refresh All passed'
