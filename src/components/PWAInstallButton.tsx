import { Download } from 'lucide-react';
import { usePWAInstall } from '../hooks/usePWAInstall';

interface PWAInstallButtonProps {
  className?: string;
}

/**
 * Botón discreto para instalar Sello Studio como app PWA en teléfono o PC
 * cuando el navegador ofrece `beforeinstallprompt`.
 */
export function PWAInstallButton({ className = '' }: PWAInstallButtonProps) {
  const { isInstallable, isInstalled, promptInstall } = usePWAInstall();

  if (!isInstallable || isInstalled) return null;

  return (
    <button
      type="button"
      onClick={() => void promptInstall()}
      className={`inline-flex items-center justify-center gap-2 rounded-xl border border-[#D8D0C2] bg-white px-4 py-2.5 text-sm font-medium text-[#181614] transition-colors hover:bg-[#EFEAE0] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#D94826] min-h-[44px] whitespace-nowrap ${className}`}
    >
      <Download className="h-4 w-4 text-[#D94826]" aria-hidden="true" />
      <span>Instalar app</span>
    </button>
  );
}
