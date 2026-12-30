import { WifiOff } from 'lucide-react';
import { useOnlineStatus } from '../hooks/useOnlineStatus';

/**
 * Aviso sobrio que aparece únicamente cuando el dispositivo pierde conexión.
 * Como el motor WASM es local, el usuario puede seguir creando stickers sin internet.
 */
export function OfflineIndicator() {
  const isOnline = useOnlineStatus();

  if (isOnline) return null;

  return (
    <div
      role="status"
      aria-live="polite"
      className="fixed top-14 left-1/2 z-50 flex -translate-x-1/2 items-center gap-2 rounded-xl border border-[#B8D8D2] bg-[#E6F4F1] px-3.5 py-2 text-xs font-medium text-[#105349] shadow-sm md:top-20"
    >
      <WifiOff className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
      <span>Sin conexión · Sello sigue funcionando en local</span>
    </div>
  );
}
