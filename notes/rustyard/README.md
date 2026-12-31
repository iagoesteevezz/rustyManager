# Alta en Rustyard

No abrir el pull request hasta que la 0.2.0 esté publicada y ningún antivirus la marque: Rustyard para una app nueva si la marca Microsoft Defender o tres motores.

1. En una copia de `rustyardorg/rustyard`, guardar [rustymanager.toml](rustymanager.toml) en `registry/apps/` y añadir al final de `registry/incumbents.toml` lo que hay en [incumbents.toml](incumbents.toml). PC Manager aún no estaba en su lista el 31 de diciembre de 2026.
2. Comprobar que `docs/site/logo.png` ya está en `main`: es el icono de la ficha.
3. Abrir el pull request con el título `feat(registry): add RustyManager`.

Cuando salga la versión con ARM64, cambiar `asset_pattern` por `RustyManager-*.exe` y quitar `arches`.
