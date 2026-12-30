// Datos exactos verificados en AI_CONTEXT.md (baterías CLI 512×512, Rust --release vs ffmpeg 4.4.2).
// En video se presenta públicamente como "Sello v1" (motor interno submodo 7).
export interface TestImageCard {
  id: string;
  label: string;
  battery: 1 | 2;
  detail: string;
  license?: string;
  accent: string;
  kind: 'cat' | 'coffee' | 'graphic' | 'alpha' | 'portrait' | 'moss' | 'macaw' | 'city';
  src?: string;
  origRes?: string;
}

export const TEST_IMAGES: TestImageCard[] = [
  { id: 'cat_512', label: 'cat_512', battery: 1, detail: 'Foto real · pelaje fino', accent: '#FF6B1A', kind: 'cat', src: 'bench/cat_512.png' },
  { id: 'coffee_512', label: 'coffee_512', battery: 1, detail: 'Foto real · tonos suaves', accent: '#F59E0B', kind: 'coffee', src: 'bench/coffee_512.png' },
  { id: 'graphic_512', label: 'graphic_512', battery: 1, detail: 'Planos y bordes nítidos', accent: '#22D3EE', kind: 'graphic', src: 'bench/graphic_512.png' },
  { id: 'cat_alpha_512', label: 'cat_alpha_512', battery: 1, detail: 'Recorte circular RGBA', accent: '#34D399', kind: 'alpha', src: 'bench/cat_512.png' },
  { id: 'portrait_512', label: 'portrait_512', battery: 2, detail: 'Retrato · pecas y pelo', license: 'CC BY 2.0', origRes: '2824×2328', accent: '#FB7185', kind: 'portrait', src: 'bench/portrait_512.png' },
  { id: 'moss_512', label: 'moss_512', battery: 2, detail: 'Macro · gotas en musgo', license: 'Dominio público', origRes: '3008×2000', accent: '#4ADE80', kind: 'moss', src: 'bench/moss_512.png' },
  { id: 'macaw_512', label: 'macaw_512', battery: 2, detail: 'Plumas ultra saturadas', license: 'CC BY-SA 4.0', origRes: '4292×2861', accent: '#F43F5E', kind: 'macaw', src: 'bench/macaw_512.png' },
  { id: 'city_512', label: 'city_512', battery: 2, detail: 'Neón y texto diminuto', license: 'CC BY-SA 4.0', origRes: '7360×4912', accent: '#38BDF8', kind: 'city', src: 'bench/city_512.png' },
];

export const SHOWCASE_REAL_PHOTOS = TEST_IMAGES.filter((x) => x.battery === 2);

export interface BarDatum {
  name: string;
  tag: string;
  kb: number;
  psnr: string;
  color: string;
  isWinner?: boolean;
}

export const PORTRAIT_Q45_BARS: BarDatum[] = [
  { name: 'GIF 256', tag: 'paleta', kb: 185.52, psnr: '39.4 dB', color: '#EF4444' },
  { name: 'WebP', tag: 'q=45', kb: 12.06, psnr: '34.9 dB', color: '#94A3B8' },
  { name: 'JPEG', tag: 'q=12', kb: 11.04, psnr: '34.3 dB', color: '#F59E0B' },
  { name: 'Sello v1', tag: 'q=45', kb: 9.95, psnr: '34.8 dB', color: '#FF6B1A', isWinner: true },
];
