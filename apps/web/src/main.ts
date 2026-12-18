// Browser entry point: loads the global styles and mounts the Svelte `App` into `#app`.

import { mount } from 'svelte';
import App from './App.svelte';
import './style.css';

mount(App, { target: document.getElementById('app')! });
