# Guión TikTok — Checkpoint 2: Benchmark REAL de la CLI (`Sello v1`)

- **Formato:** Vertical `9:16` (`1080×1920`, `30 fps`), voz rápida `es-CO-GonzaloNeural` (`+18%`, `+3Hz`), beat `124 BPM`.
- **Diferencia clave:** Todos los números, tamaños (`KB`), deltas vs WebP, comparativas vs GIF y tiempos (`encodeMs` / `decodeMs`) los calcula **en vivo** el binario `sello` compilado desde `main` (`Rust 1.101.0 --release`) sobre las **exactas 8 imágenes mostradas en pantalla**, más el primer meme real (`OSTIAS`, `228×221`, `5.11 KB` JPEG).

## Escenas
1. **`hook`:** *"¿Qué pasa si pruebas tu propio formato en Rust con las ocho imágenes reales de este video? Nada de números reciclados: hoy corremos el benchmark en vivo."*
2. **`memeFalse`:** *"Esta fue la primera imagen que probamos: un meme de apenas doscientos veintiocho por doscientos veintiuno y X kilobytes en JPEG. Con eso salían resultados falsos."*
3. **`grid8`:** *"Por eso esta vez metimos exactamente estas ocho imágenes limpias en quinientos doce por quinientos doce directo al binario de Sello en Rust."*
4. **`cliCapture`:** *"Y no lo digo yo, lo dice la CLI. Mira la captura real de la consola corriendo las ocho pruebas: decodifica en promedio en X milisegundos."*
5. **`allResults`:** *"Aquí están los resultados de todas, no solo una: en total Sello pesó X kilobytes frente a Y en GIF, llegando hasta Z veces menos y ganando a WebP en N de ocho."*
6. **`outro`:** *"Aclaración importante: esto aún no está listo para uso público, pero lo seguiremos mejorando. Comenta qué imagen difícil metemos en la próxima prueba."*
