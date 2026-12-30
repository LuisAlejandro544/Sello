import { useCallback, useEffect, useState } from 'react';
import { Header, type ScreenId } from './components/Header';
import { LibraryScreen } from './components/LibraryScreen';
import { OfflineIndicator } from './components/OfflineIndicator';
import { SdkScreen } from './components/SdkScreen';
import { StickerStudio } from './components/StickerStudio';
import { WelcomeScreen } from './components/WelcomeScreen';
import { countStickers } from './lib/slloStorage';

/**
 * Aplicación principal de Sello Studio (PWA 100% local con Rust WebAssembly).
 * Separa claramente las 4 pantallas: Inicio, Estudio, Biblioteca local y SDK web.
 * Admite `?autostart=1` para entrar directamente al estudio.
 */
export function App() {
  const [activeScreen, setActiveScreen] = useState<ScreenId>(() => {
    if (typeof window === 'undefined') return 'welcome';
    const params = new URLSearchParams(window.location.search);
    return params.get('autostart') === '1' ? 'studio' : 'welcome';
  });
  const [libraryCount, setLibraryCount] = useState<number>(0);
  const [refreshSignal, setRefreshSignal] = useState<number>(0);

  const refreshLibraryCount = useCallback(async () => {
    try {
      const total = await countStickers();
      setLibraryCount(total);
    } catch {
      // Navegadores sin IndexedDB conservan contador 0 sin bloquear la interfaz
    }
  }, []);

  useEffect(() => {
    void refreshLibraryCount();
  }, [refreshLibraryCount]);

  const handleLibraryChanged = useCallback(() => {
    setRefreshSignal((n) => n + 1);
    void refreshLibraryCount();
  }, [refreshLibraryCount]);

  const handleNavigate = (screen: ScreenId) => {
    setActiveScreen(screen);
    window.scrollTo({ top: 0, behavior: 'auto' });
  };

  return (
    <div className="flex min-h-screen flex-col bg-[#F7F4EE] text-[#181614]">
      <Header
        activeScreen={activeScreen}
        libraryCount={libraryCount}
        onNavigate={handleNavigate}
      />
      <OfflineIndicator />

      <main className="flex-1">
        {activeScreen === 'welcome' && <WelcomeScreen onNavigate={handleNavigate} />}
        {activeScreen === 'studio' && (
          <StickerStudio onLibraryChanged={handleLibraryChanged} />
        )}
        {activeScreen === 'library' && (
          <LibraryScreen
            refreshSignal={refreshSignal}
            onLibraryChanged={handleLibraryChanged}
            onGoToStudio={() => handleNavigate('studio')}
          />
        )}
        {activeScreen === 'sdk' && <SdkScreen />}
      </main>

      <footer className="hidden border-t border-[#E5DFD3] bg-[#F2EEE6] py-6 md:block">
        <div className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-6 text-xs text-[#5E584E]">
          <p>
            <strong className="font-semibold text-[#181614]">Sello Studio</strong> · Formato binario propio <span className="font-mono-tabular">.sllo</span> (MIT / Apache-2.0)
          </p>
          <p>Procesamiento 100% local en WebAssembly · Sin subida de fotos ni rastreadores.</p>
        </div>
      </footer>
    </div>
  );
}

export default App;
