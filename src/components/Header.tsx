import { Code2, FolderOpen, Home, Stamp } from 'lucide-react';
import { PWAInstallButton } from './PWAInstallButton';

export type ScreenId = 'welcome' | 'studio' | 'library' | 'sdk';

interface HeaderProps {
  activeScreen: ScreenId;
  libraryCount: number;
  onNavigate: (screen: ScreenId) => void;
}

const NAV_ITEMS: { id: ScreenId; label: string; icon: typeof Home }[] = [
  { id: 'welcome', label: 'Inicio', icon: Home },
  { id: 'studio', label: 'Estudio', icon: Stamp },
  { id: 'library', label: 'Biblioteca', icon: FolderOpen },
  { id: 'sdk', label: 'SDK', icon: Code2 },
];

/**
 * Navegación principal adaptativa:
 * - Escritorio (`md+`): barra superior limpia de 3 zonas (marca · enlaces · CTA).
 * - Móvil: barra superior compacta (52px) + pestañas inferiores alcanzables con el pulgar.
 */
export function Header({ activeScreen, libraryCount, onNavigate }: HeaderProps) {
  return (
    <>
      <header className="sticky top-0 z-40 border-b border-[#E5DFD3] bg-[#F7F4EE]/92 backdrop-blur-md">
        <div className="mx-auto flex h-[52px] max-w-6xl items-center justify-between gap-4 px-4 sm:px-6 md:h-16 md:gap-8">
          <button
            type="button"
            onClick={() => onNavigate('welcome')}
            className="flex items-center gap-2.5 whitespace-nowrap rounded-lg py-1 text-left focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#D94826]"
            aria-label="Ir al inicio de Sello"
          >
            <img
              src="/icon.svg"
              alt=""
              width={28}
              height={28}
              className="h-7 w-7 rounded-lg"
            />
            <span className="font-display text-xl font-bold tracking-tight text-[#181614]">
              Sello
            </span>
          </button>

          <nav
            aria-label="Navegación principal"
            className="hidden items-center gap-1 md:flex"
          >
            {NAV_ITEMS.map((item) => {
              const isActive = activeScreen === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onNavigate(item.id)}
                  aria-current={isActive ? 'page' : undefined}
                  className={`flex items-center gap-1.5 whitespace-nowrap rounded-lg px-3.5 py-2 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#D94826] ${
                    isActive
                      ? 'bg-[#EFEAE0] text-[#181614]'
                      : 'text-[#5E584E] hover:bg-[#EFEAE0]/60 hover:text-[#181614]'
                  }`}
                >
                  <span>{item.label}</span>
                  {item.id === 'library' && libraryCount > 0 && (
                    <span className="font-mono-tabular text-xs text-[#D94826]">
                      {libraryCount}
                    </span>
                  )}
                </button>
              );
            })}
          </nav>

          <div className="flex items-center gap-3">
            <PWAInstallButton className="hidden lg:inline-flex" />
            {activeScreen !== 'studio' && (
              <button
                type="button"
                onClick={() => onNavigate('studio')}
                className="inline-flex min-h-[40px] items-center justify-center whitespace-nowrap rounded-xl bg-[#D94826] px-4 py-2 text-sm font-semibold text-white transition-colors hover:bg-[#BF3B1C] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#D94826] md:min-h-[42px]"
              >
                Abrir estudio
              </button>
            )}
          </div>
        </div>
      </header>

      {/* Navegación inferior ergonómica para teléfonos (pulgar) */}
      <nav
        aria-label="Navegación móvil"
        className="fixed right-0 bottom-0 left-0 z-40 border-t border-[#E5DFD3] bg-[#FFFFFF]/95 backdrop-blur-md md:hidden pb-safe"
      >
        <div className="mx-auto grid h-[58px] max-w-md grid-cols-4 items-center">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isActive = activeScreen === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => onNavigate(item.id)}
                aria-current={isActive ? 'page' : undefined}
                className={`relative flex min-h-[48px] flex-col items-center justify-center gap-0.5 transition-colors focus-visible:outline-2 focus-visible:outline-offset-[-4px] focus-visible:outline-[#D94826] ${
                  isActive ? 'text-[#D94826]' : 'text-[#5E584E]'
                }`}
              >
                <Icon className="h-[20px] w-[20px]" strokeWidth={isActive ? 2.4 : 1.9} aria-hidden="true" />
                <span className="text-[11px] font-medium leading-none tracking-tight">
                  {item.label}
                </span>
                {item.id === 'library' && libraryCount > 0 && (
                  <span className="font-mono-tabular absolute top-1.5 right-[22%] text-[10px] font-bold text-[#D94826]">
                    {libraryCount}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      </nav>
    </>
  );
}
