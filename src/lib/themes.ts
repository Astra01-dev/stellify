export type CatppuccinFlavor = 'latte' | 'frappe' | 'macchiato' | 'mocha';

export interface ThemeMeta {
  id: CatppuccinFlavor;
  name: string;
  isDark: boolean;
  swatches: [string, string, string, string];
}

export const CATPPUCCIN_THEMES: ThemeMeta[] = [
  {
    id: 'latte',
    name: 'Catppuccin Latte (Clair)',
    isDark: false,
    swatches: ['#eff1f5', '#8839ef', '#1e66f5', '#40a02b']
  },
  {
    id: 'frappe',
    name: 'Catppuccin Frappé (Sombre doux)',
    isDark: true,
    swatches: ['#303446', '#ca9ee6', '#8caaee', '#a6d189']
  },
  {
    id: 'macchiato',
    name: 'Catppuccin Macchiato (Sombre moyen)',
    isDark: true,
    swatches: ['#24273a', '#c6a0f6', '#8aadf4', '#a6da95']
  },
  {
    id: 'mocha',
    name: 'Catppuccin Mocha (Sombre profond)',
    isDark: true,
    swatches: ['#1e1e2e', '#cba6f7', '#89b4fa', '#a6e3a1']
  }
];
