import { hydrate, mount } from 'svelte';
import App from './App.svelte';
import './portal.css';

const target = document.getElementById('app');
const start = target.hasChildNodes() ? hydrate : mount;
start(App, { target });
