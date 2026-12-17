import { mount } from 'svelte';
import App from './App.svelte';
import './styles/tokens.css';
import './styles/base.css';

const target = document.getElementById('app');
if (target === null) {
  throw new Error('The element #app is missing in index.html.');
}

export default mount(App, { target });
