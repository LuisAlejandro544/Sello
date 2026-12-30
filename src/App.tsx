/**
 * @license
 * SPDX-License-Identifier: Apache-2.0
 */

/**
 * Componente principal de la aplicación.
 * Su única función es renderizar el encabezado "Hello World"
 * centrado dentro de la ventana principal usando estructura HTML semántica.
 */
export default function App() {
  return (
    <main className="flex min-h-screen items-center justify-center bg-white text-neutral-900">
      <h1 className="text-4xl font-semibold tracking-tight">Hello World</h1>
    </main>
  );
}
