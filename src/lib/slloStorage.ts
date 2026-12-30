/**
 * Almacenamiento local persistente en `IndexedDB` para guardar stickers `.sllo`
 * directamente en el teléfono o PC del usuario (sin servidores ni límites pequeños).
 */

export interface StoredSticker {
  id: string;
  name: string;
  caption: string;
  width: number;
  height: number;
  totalBytes: number;
  rawVideoBytes: number;
  isLossy: boolean;
  quality: number | null;
  cleanAlpha: boolean;
  psnrDb: number;
  maxError: number;
  createdAt: number;
  bytes: ArrayBuffer;
}

const DB_NAME = 'sello-studio-db';
const DB_VERSION = 1;
const STORE_NAME = 'stickers';

/**
 * Abre (o inicializa) la base de datos local `IndexedDB`.
 */
function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    if (typeof indexedDB === 'undefined') {
      reject(new Error('Tu navegador no admite almacenamiento IndexedDB.'));
      return;
    }
    const req = indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(STORE_NAME)) {
        const store = db.createObjectStore(STORE_NAME, { keyPath: 'id' });
        store.createIndex('createdAt', 'createdAt', { unique: false });
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error ?? new Error('No se pudo abrir IndexedDB.'));
  });
}

/**
 * Guarda un sticker `.sllo` en la biblioteca local.
 */
export async function saveSticker(sticker: StoredSticker): Promise<void> {
  const db = await openDb();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, 'readwrite');
    tx.objectStore(STORE_NAME).put(sticker);
    tx.oncomplete = () => {
      db.close();
      resolve();
    };
    tx.onerror = () => {
      db.close();
      reject(tx.error ?? new Error('No se pudo guardar el sticker.'));
    };
  });
}

/**
 * Lista todos los stickers guardados ordenados del más reciente al más antiguo.
 */
export async function listStickers(): Promise<StoredSticker[]> {
  const db = await openDb();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, 'readonly');
    const req = tx.objectStore(STORE_NAME).getAll();
    req.onsuccess = () => {
      db.close();
      const rows = (req.result as StoredSticker[]) ?? [];
      rows.sort((a, b) => b.createdAt - a.createdAt);
      resolve(rows);
    };
    req.onerror = () => {
      db.close();
      reject(tx.error ?? new Error('No se pudo leer la biblioteca local.'));
    };
  });
}

/**
 * Elimina un sticker por identificador.
 */
export async function deleteSticker(id: string): Promise<void> {
  const db = await openDb();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, 'readwrite');
    tx.objectStore(STORE_NAME).delete(id);
    tx.oncomplete = () => {
      db.close();
      resolve();
    };
    tx.onerror = () => {
      db.close();
      reject(tx.error ?? new Error('No se pudo eliminar el sticker.'));
    };
  });
}

/**
 * Cuenta cuántos stickers existen actualmente en la biblioteca local.
 */
export async function countStickers(): Promise<number> {
  const db = await openDb();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, 'readonly');
    const req = tx.objectStore(STORE_NAME).count();
    req.onsuccess = () => {
      db.close();
      resolve(req.result ?? 0);
    };
    req.onerror = () => {
      db.close();
      reject(tx.error ?? new Error('No se pudo contar los stickers.'));
    };
  });
}
