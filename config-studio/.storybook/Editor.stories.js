import Examples from './Examples.svelte';
import { THEMES } from '../ui/state/theme.svelte';

export default {
  title: 'Config Studio',
  component: Examples,
  argTypes: {
    theme: { control: 'select', options: ['', ...THEMES.map(item => item.id)] },
    example: { control: false },
  },
};

export const Buttons = { args: { example: 'buttons' } };
export const Host = { args: { example: 'host' } };
export const Password = { args: { example: 'users.0.password' } };
export const Users = { args: { example: 'collection', theme: 'latte' } };
export const Preview = { args: { example: 'preview' } };
