# Installe un outil distribué par npm, avec un Node à part : celui de l'utilisateur, s'il en a un, ne
# change pas. Arguments : paquet, programme.
set -eu
package=$1 program=$2
tools="$HOME/.local/share/relay-tools"
base=https://nodejs.org/dist/latest-v24.x
case "$(uname -m)" in
  x86_64) arch=x64 ;;
  aarch64 | arm64) arch=arm64 ;;
  *) echo "Node.js n'est pas proposé pour ce processeur : $(uname -m)" >&2; exit 1 ;;
esac
mkdir -p "$tools/npm" "$HOME/.local/bin"
# Deux installations en même temps se marcheraient dessus.
exec 9>"$tools/.lock"
if command -v flock >/dev/null; then flock 9; fi

work=$(mktemp -d "$tools/.tmp.XXXXXX")
trap 'rm -rf "$work"' EXIT
curl -fsSL --proto '=https' "$base/SHASUMS256.txt" -o "$work/sums"
file=$(grep -o "node-v24[0-9.]*-linux-$arch\.tar\.gz" "$work/sums" | head -n 1)
[ -n "$file" ] || { echo "Node.js est introuvable sur nodejs.org" >&2; exit 1; }
node=${file%.tar.gz}
if [ ! -x "$tools/$node/bin/node" ]; then
  echo "Téléchargement de Node.js, une seule fois pour tous ces outils"
  curl -fsSL --proto '=https' "$base/$file" -o "$work/$file"
  (cd "$work" && grep " $file\$" sums | sha256sum -c -)
  tar -xzf "$work/$file" -C "$work"
  rm -rf "${tools:?}/$node"
  mv "$work/$node" "$tools/$node"
fi
ln -sfn "$node" "$tools/node"
for old in "$(cd "$tools" && pwd -P)"/node-v*; do
  [ "${old##*/}" != "$node" ] || continue
  # Un outil ouvert relance Node par ce chemin : on y reviendra la prochaine fois.
  ls -l /proc/[0-9]*/exe 2>/dev/null | grep -qF " $old/" || rm -rf "$old"
done

PATH="$tools/node/bin:$PATH" npm install -g --prefix "$tools/npm/$program" \
  --no-fund --no-audit --no-update-notifier --loglevel=error "$package@latest"
installed="$tools/npm/$program/bin/$program"
[ -e "$installed" ] || { echo "$package ne contient pas de programme $program" >&2; exit 1; }

# Lanceur : le Node à part sert à l'outil, et en dernier recours aux programmes qu'il lance.
at='"$HOME/.local/share/relay-tools'
run="$at/npm/$program/bin/$program\""
if head -n 1 "$installed" | grep -aq '^#!.*node'; then run="$at/node/bin/node\" $run"; fi
cat > "$work/launcher" <<END
#!/bin/sh
# Écrit par Relay.
PATH="\$PATH:\$HOME/.local/share/relay-tools/node/bin"
export PATH
exec $run "\$@"
END
chmod 755 "$work/launcher"
mv -f "$work/launcher" "$HOME/.local/bin/$program"
