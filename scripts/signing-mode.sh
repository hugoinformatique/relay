#!/usr/bin/env bash
# Décide si l'app sera signée par Apple, d'après les secrets présents. Écrit « adhoc » ou « apple ».
# Une partie seulement des secrets est une erreur : on ne livre pas une version non signée par mégarde.
set -euo pipefail
names=(APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_SIGNING_IDENTITY
    APPLE_API_ISSUER APPLE_API_KEY APPLE_API_PRIVATE_KEY)
missing=()
for name in "${names[@]}"; do [ -n "${!name:-}" ] || missing+=("$name"); done

if [ ${#missing[@]} -eq 0 ]; then
    echo apple
elif [ ${#missing[@]} -eq ${#names[@]} ]; then
    echo adhoc
else
    echo "Signature Apple incomplète, secrets manquants : ${missing[*]}" >&2
    exit 1
fi
