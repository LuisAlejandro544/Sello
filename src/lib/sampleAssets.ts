/**
 * Recursos visuales originales incluidos en el estudio para probar Sello
 * sin necesidad de subir archivos ni depender de servidores externos.
 */

export interface SamplePreset {
  id: string;
  label: string;
  imageUrl: string;
  defaultCaption: string;
  defaultCircleCutout: boolean;
  captionPosition: 'top' | 'center' | 'bottom';
}

export const HERO_IMAGE_URL = '/src/assets/images/hero_sticker_studio_1798623802155.jpg';

export const SAMPLE_PRESETS: SamplePreset[] = [
  {
    id: 'cat',
    label: 'Gato impactado',
    imageUrl: '/src/assets/images/sample_cat_meme_1798623801858.jpg',
    defaultCaption: 'CÓMO QUE ES LUNES',
    defaultCircleCutout: false,
    captionPosition: 'bottom',
  },
  {
    id: 'coffee',
    label: 'Café en pausa',
    imageUrl: '/src/assets/images/sample_coffee_mood_1798623802069.jpg',
    defaultCaption: 'NO ME HABLEN',
    defaultCircleCutout: true,
    captionPosition: 'bottom',
  },
];
