# Installe gh, l'outil officiel de GitHub, dans le home : ni root, ni dépôt de paquets.
set -eu
tools="$HOME/.local/share/relay-tools"
releases=https://github.com/cli/cli/releases
case "$(uname -m)" in
  x86_64) arch=amd64 ;;
  aarch64 | arm64) arch=arm64 ;;
  *) echo "GitHub ne propose pas gh pour ce processeur : $(uname -m)" >&2; exit 1 ;;
esac
mkdir -p "$tools" "$HOME/.local/bin"
latest=$(curl -fsS --proto '=https' -o /dev/null -w '%{redirect_url}' "$releases/latest")
version=${latest##*/v}
case "$version" in
  '' | *[!0-9.]*) echo "La dernière version de gh est introuvable" >&2; exit 1 ;;
esac
name="gh_${version}_linux_$arch"
work=$(mktemp -d "$tools/.tmp.XXXXXX")
trap 'rm -rf "$work"' EXIT
echo "Téléchargement de gh $version"
curl -fsSL --proto '=https' "$releases/download/v$version/gh_${version}_checksums.txt" -o "$work/sums"
curl -fsSL --proto '=https' "$releases/download/v$version/$name.tar.gz" -o "$work/$name.tar.gz"
(cd "$work" && grep " $name\.tar\.gz\$" sums | sha256sum -c -)
tar -xzf "$work/$name.tar.gz" -C "$work"
# Remplacé d'un coup : un gh en cours garde son fichier jusqu'à la fin.
mv -f "$work/$name/bin/gh" "$tools/.gh-$version"
mv -f "$tools/.gh-$version" "$tools/gh"
ln -sfn ../share/relay-tools/gh "$HOME/.local/bin/gh"
"$HOME/.local/bin/gh" --version
